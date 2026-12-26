#![cfg_attr(windows, windows_subsystem = "windows")]
//! The window: record or drop a hum, see its notes, fix them, take the MIDI.
use anyhow::Result;
use eframe::egui::{self, Align2, Color32, FontId, Key, Pos2, Rect, RichText, Sense, Stroke, vec2};
use humcatch::{audio, device::{self, Player, Recorder}, library::{self, Library, Saved}, soundcraft, tempo::Confidence, tune::{How, Snap, Tune, key_name}};
use std::{path::PathBuf, sync::mpsc, time::Instant};

const INK: Color32 = Color32::from_rgb(0x15, 0x1a, 0x21);
const PANEL: Color32 = Color32::from_rgb(0x1c, 0x23, 0x2c);
const LINE: Color32 = Color32::from_rgb(0x2b, 0x35, 0x41);
const TEXT: Color32 = Color32::from_rgb(0xe8, 0xe6, 0xdf);
const DIM: Color32 = Color32::from_rgb(0x9a, 0xa6, 0xb2);
const NOTE: Color32 = Color32::from_rgb(0xf2, 0xb1, 0x4b);
const CHOSEN: Color32 = Color32::from_rgb(0xff, 0xdf, 0xa3);
const RED: Color32 = Color32::from_rgb(0xe0, 0x5a, 0x4e);

type Heard = Result<Saved>;

struct Playing {
    player: Player,
    /// The tune is playing, not the recording, so the playhead can follow it.
    tune: bool,
}

struct App {
    library: Library,
    ids: Vec<String>,
    current: Option<Saved>,
    chosen: Option<usize>,
    /// A note being dragged to another key, and the key it was on.
    dragged: Option<(usize, u8, f32)>,
    recorder: Option<Recorder>,
    working: Option<mpsc::Receiver<Heard>>,
    playing: Option<Playing>,
    taps: Vec<Instant>,
    message: Option<(String, bool)>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, library: Library) -> App {
        let mut v = egui::Visuals::dark();
        v.panel_fill = INK;
        v.window_fill = PANEL;
        v.override_text_color = Some(TEXT);
        // Ticks and drop-down arrows, which are dim otherwise.
        v.widgets.inactive.fg_stroke = Stroke::new(2.0_f32, TEXT);
        v.widgets.hovered.fg_stroke = Stroke::new(2.0_f32, TEXT);
        v.widgets.inactive.bg_fill = LINE;
        v.selection.bg_fill = Color32::from_rgb(0x5c, 0x46, 0x20);
        v.selection.stroke = Stroke::new(1.0_f32, CHOSEN);
        // The same look whether Windows is set to light or dark.
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        cc.egui_ctx.set_visuals_of(egui::Theme::Dark, v);
        cc.egui_ctx.all_styles_mut(|s| {
            s.spacing.button_padding = vec2(12.0, 7.0);
            s.spacing.item_spacing = vec2(8.0, 8.0);
            s.always_scroll_the_only_direction = true;
            for (style, size) in [(egui::TextStyle::Body, 15.0), (egui::TextStyle::Button, 15.0), (egui::TextStyle::Small, 12.5)] {
                s.text_styles.insert(style, FontId::proportional(size));
            }
        });
        let ids = library.ids().unwrap_or_default();
        let current = ids.first().and_then(|id| library.get(id).ok());
        App { library, ids, current, chosen: None, dragged: None, recorder: None, working: None, playing: None, taps: Vec::new(), message: None }
    }

    fn say<T>(&mut self, r: Result<T>) -> Option<T> {
        match r {
            Ok(v) => Some(v),
            Err(e) => {
                self.message = Some((format!("{e:#}"), true));
                None
            }
        }
    }

    fn show(&mut self, saved: Saved) {
        (self.current, self.chosen, self.dragged, self.playing) = (Some(saved), None, None, None);
        self.taps.clear();
        self.ids = self.library.ids().unwrap_or_default();
    }

    /// Hears a recording away from the window's thread.
    fn hear(&mut self, ctx: &egui::Context, work: impl FnOnce(&Library) -> Heard + Send + 'static) {
        let (send, receive) = mpsc::channel();
        let (root, ctx) = (self.library.root().to_owned(), ctx.clone());
        std::thread::spawn(move || {
            let _ = send.send(Library::open(root).and_then(|l| work(&l)));
            ctx.request_repaint();
        });
        (self.working, self.message, self.playing) = (Some(receive), None, None);
    }

    fn hear_file(&mut self, ctx: &egui::Context, path: PathBuf) {
        self.hear(ctx, move |l| {
            // Keep the file's name when it can be a tune's name.
            let name: String = path.file_stem().unwrap_or_default().to_string_lossy().chars().map(|c| if c.is_alphanumeric() || " -_".contains(c) { c } else { ' ' }).take(60).collect();
            let (mono, rate) = audio::load(&path)?;
            l.add(&mono, rate, Some(name.trim()).filter(|n| !n.is_empty()), How::default())
        });
    }

    fn toggle_recording(&mut self, ctx: &egui::Context) {
        if let Some(r) = self.recorder.take() {
            let (mono, rate) = r.finish();
            self.hear(ctx, move |l| l.add(&mono, rate, None, How::default()));
        } else if self.working.is_none() {
            (self.playing, self.message) = (None, None);
            self.recorder = self.say(Recorder::start());
        }
    }

    fn play(&mut self, tune: bool) {
        if self.playing.take().is_some_and(|p| p.tune == tune) {
            return;
        }
        let Some(saved) = &self.current else { return };
        let sound = if tune { Ok((device::render(&saved.tune, 44_100), 44_100)) } else { audio::load(&saved.wav()) };
        let player = sound.and_then(|(x, rate)| Player::start(x, rate));
        self.playing = self.say(player).map(|player| Playing { player, tune });
    }

    /// Makes a change to the tune and saves it.
    fn edit(&mut self, change: impl FnOnce(&mut Saved) -> Result<()>) {
        let Some(saved) = &mut self.current else { return };
        let r = change(saved).and_then(|()| self.library.save(saved));
        (self.playing, self.message) = (None, None);
        self.say(r);
    }

    fn tap(&mut self) {
        let now = Instant::now();
        if self.taps.last().is_some_and(|t| now.duration_since(*t).as_secs_f32() > 2.0) {
            self.taps.clear();
        }
        self.taps.push(now);
        if let ([first, .., last], n @ 4..) = (self.taps.as_slice(), self.taps.len()) {
            let bpm = (60.0 * (n - 1) as f32 / last.duration_since(*first).as_secs_f32()).round();
            self.edit(|s| s.tune.set_bpm(bpm));
        }
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            let recording = self.recorder.is_some();
            let (label, fill) = if recording { ("Stop", RED) } else { ("Record", NOTE) };
            let b = egui::Button::new(RichText::new(label).size(18.0).strong().color(INK)).fill(fill).min_size(vec2(120.0, 44.0));
            if ui.add_enabled(self.working.is_none(), b).on_hover_text("R").clicked() {
                self.toggle_recording(&ctx);
            }
            if let Some(r) = &self.recorder {
                ui.label(RichText::new(format!("{:.1} s", r.seconds())).size(18.0).monospace());
                let (rect, _) = ui.allocate_exact_size(vec2(180.0, 10.0), Sense::hover());
                ui.painter().rect_filled(rect, 5.0, LINE);
                let level = ((r.level() + 60.0) / 55.0).clamp(0.0, 1.0);
                ui.painter().rect_filled(Rect::from_min_size(rect.min, vec2(rect.width() * level, rect.height())), 5.0, NOTE);
                ui.label(RichText::new("Hum away. \"Da da da\" is easiest to read.").color(DIM));
            } else if self.working.is_some() {
                ui.spinner();
                ui.label("Listening back...");
            } else {
                if ui.add(egui::Button::new("Open a recording...").min_size(vec2(0.0, 44.0))).clicked()
                    && let Some(p) = rfd::FileDialog::new().add_filter("Audio", &["wav", "mp3", "flac", "ogg", "m4a", "aac", "mp4"]).pick_file()
                {
                    self.hear_file(&ctx, p);
                }
                ui.label(RichText::new("or drop one here").color(DIM));
            }
        });
    }

    fn tempo_row(&mut self, ui: &mut egui::Ui) {
        let Some(tune) = self.current.as_ref().map(|s| s.tune.clone()) else { return };
        ui.horizontal_wrapped(|ui| {
            let mut bpm = tune.bpm;
            let r = ui.add(egui::DragValue::new(&mut bpm).range(humcatch::tempo::MIN_BPM..=humcatch::tempo::MAX_BPM).speed(0.25).max_decimals(1).suffix(" BPM"));
            if r.on_hover_text("Drag, or click to type").changed() {
                self.edit(|s| s.tune.set_bpm(bpm));
            }
            let fits = |b: f32| (humcatch::tempo::MIN_BPM..=humcatch::tempo::MAX_BPM).contains(&b);
            for (label, by, why) in [("Half", 0.5, "The beat is half as fast"), ("Double", 2.0, "The beat is twice as fast")] {
                if ui.add_enabled(fits(tune.bpm * by), egui::Button::new(label)).on_hover_text(why).clicked() {
                    self.edit(|s| s.tune.set_bpm(tune.bpm * by));
                }
            }
            let taps = self.taps.len();
            let label = if (1..4).contains(&taps) { format!("Tap ({} more)", 4 - taps) } else { "Tap".into() };
            if ui.button(label).on_hover_text("Click along with the beat (T)").clicked() {
                self.tap();
            }
            ui.add_space(8.0);
            let mut snap = tune.snap;
            let name = |s: Snap| match s {
                Snap::Off => "As sung",
                Snap::Quarter => "1/4 notes",
                Snap::Eighth => "1/8 notes",
                Snap::Sixteenth => "1/16 notes",
            };
            ui.label(RichText::new("Snap to").color(DIM));
            egui::ComboBox::from_id_salt("snap").selected_text(name(snap)).show_ui(ui, |ui| {
                for s in Snap::ALL {
                    ui.selectable_value(&mut snap, s, name(s));
                }
            });
            if snap != tune.snap {
                self.edit(|s| {
                    s.tune.set_snap(snap);
                    Ok(())
                });
            }
            let mut small_steps = tune.small_steps;
            let why = "Keep small changes in pitch as notes instead of correcting them.\nThis listens again, so notes you changed by hand are reset.";
            if ui.checkbox(&mut small_steps, "Keep small steps").on_hover_text(why).changed()
                && let Some(id) = self.current.as_ref().map(|s| s.id.clone())
            {
                self.hear(&ui.ctx().clone(), move |l| {
                    let mut saved = l.get(&id)?;
                    saved.rehear(small_steps)?;
                    l.save(&saved)?;
                    Ok(saved)
                });
            }
            ui.add_space(8.0);
            if let Some(k) = &tune.likely_key {
                ui.label(format!("Likely {k}"));
            }
            let sure = match tune.bpm_confidence {
                Confidence::Low => "Tempo is a guess: tap it if it feels wrong",
                Confidence::Medium => "Tempo is fairly sure",
                Confidence::High | Confidence::Set => "",
            };
            ui.label(RichText::new(sure).color(DIM));
        });
    }

    /// A long tune scrolls sideways, and follows itself while it plays.
    fn roll(&mut self, ui: &mut egui::Ui, height: f32) {
        let Some(saved) = &self.current else { return };
        let tune = saved.tune.clone();
        egui::ScrollArea::horizontal().id_salt(&saved.id).drag_to_scroll(false).show(ui, |ui| self.notes(ui, &tune, height));
    }

    fn notes(&mut self, ui: &mut egui::Ui, tune: &Tune, height: f32) {
        let beats = (tune.beats().ceil().max(4.0) / 4.0).ceil() * 4.0;
        let (area, response) = ui.allocate_exact_size(vec2(ui.available_width().max(beats * 26.0), height), Sense::click_and_drag());
        // The names of the keys stay at the left edge of what is in view.
        let left = ui.clip_rect().left().max(area.left());
        let paint = ui.painter_at(area);
        paint.rect_filled(area, 6.0, PANEL);
        // While a note is dragged the view holds still.
        let keys = || tune.notes.iter().enumerate().map(|(i, n)| self.dragged.filter(|d| d.0 == i).map_or(n.key, |d| d.1));
        let (low, high) = (keys().min().unwrap_or(60) as i32 - 3, keys().max().unwrap_or(60) as i32 + 3);
        let gutter = 44.0;
        let row = (area.height() - 22.0) / (high - low + 1) as f32;
        let x = |beat: f32| area.left() + gutter + beat / beats * (area.width() - gutter - 10.0);
        let y = |key: i32| area.top() + (high - key) as f32 * row;

        for key in low..=high {
            if [1, 3, 6, 8, 10].contains(&key.rem_euclid(12)) {
                paint.rect_filled(Rect::from_min_max(Pos2::new(left, y(key)), Pos2::new(area.right(), y(key) + row)), 0.0, INK.gamma_multiply(0.55));
            }
        }
        for b in 0..=beats as i32 {
            let bar = b % 4 == 0;
            if bar || x(1.0) - x(0.0) > 8.0 {
                paint.vline(x(b as f32), area.top()..=area.bottom() - 22.0, Stroke::new(if bar { 1.5 } else { 0.5_f32 }, LINE));
            }
            if bar && (b as f32) < beats {
                paint.text(Pos2::new(x(b as f32) + 4.0, area.bottom() - 4.0), Align2::LEFT_BOTTOM, format!("bar {}", b / 4 + 1), FontId::proportional(12.0), DIM);
            }
        }
        let boxes: Vec<Rect> = tune
            .notes
            .iter()
            .map(|n| Rect::from_min_max(Pos2::new(x(n.beat) + 1.0, y(n.key.into()) + 1.0), Pos2::new((x(n.beat + n.beats) - 1.0).max(x(n.beat) + 4.0), y(n.key.into()) + row - 1.0)))
            .collect();
        for (i, (r, n)) in boxes.iter().zip(&tune.notes).enumerate() {
            let fill = if self.chosen == Some(i) { CHOSEN } else { NOTE };
            paint.rect_filled(*r, 3.0, fill);
            if r.width() > 26.0 && row > 11.0 {
                paint.text(r.left_center() + vec2(5.0, 0.0), Align2::LEFT_CENTER, &n.name, FontId::proportional(row.min(13.0)), INK);
            }
        }
        paint.rect_filled(Rect::from_min_max(Pos2::new(left, area.top()), Pos2::new(left + gutter - 3.0, area.bottom())), 0.0, PANEL);
        for key in low..=high {
            if (row > 12.0 || key.rem_euclid(12) == 0) && (0..128).contains(&key) {
                paint.text(Pos2::new(left + gutter - 8.0, y(key) + row / 2.0), Align2::RIGHT_CENTER, key_name(key as u8), FontId::proportional(row.clamp(9.0, 12.5)), DIM);
            }
        }
        if let Some(p) = self.playing.as_ref().filter(|p| p.tune) {
            let at = p.player.seconds() * tune.bpm / 60.0;
            if at <= beats {
                paint.vline(x(at), area.top()..=area.bottom() - 22.0, Stroke::new(1.5_f32, TEXT));
                // Turns the page when the playhead leaves it.
                if x(at) > ui.clip_rect().right() - 10.0 || x(at) < left + gutter - 3.0 {
                    let page = Rect::from_min_size(Pos2::new(x(at) - gutter - 10.0, area.top()), vec2(1.0, 1.0));
                    ui.scroll_to_rect_animation(page, Some(egui::Align::LEFT), egui::style::ScrollAnimation::none());
                }
            }
        }

        let under = |p: Pos2| boxes.iter().position(|r| r.expand2(vec2(0.0, 2.0)).contains(p));
        if response.hover_pos().is_some_and(|p| under(p).is_some()) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        }
        let pressed = ui.input(|i| i.pointer.press_origin());
        if response.clicked() {
            self.chosen = response.interact_pointer_pos().and_then(under);
        }
        if response.drag_started()
            && let Some(from) = pressed
        {
            self.chosen = under(from);
            self.dragged = self.chosen.map(|i| (i, tune.notes[i].key, from.y));
        }
        if let (Some((i, was, from)), Some(p)) = (self.dragged, response.interact_pointer_pos()) {
            let key = (i32::from(was) - ((p.y - from) / row).round() as i32).clamp(0, 127) as u8;
            if key != tune.notes[i].key {
                self.edit(|s| s.tune.set_key(i, key));
            }
        }
        if response.drag_stopped() {
            self.dragged = None;
        }
    }

    fn actions(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            let on = |tune| self.playing.as_ref().is_some_and(|p| p.tune == tune);
            let (tune_on, hum_on) = (on(true), on(false));
            if ui.button(if tune_on { "Stop" } else { "Play notes" }).on_hover_text("Space").clicked() {
                self.play(true);
            }
            if ui.button(if hum_on { "Stop" } else { "Play my hum" }).clicked() {
                self.play(false);
            }
            ui.separator();
            if ui.button(RichText::new("Open in SoundCraft").strong()).clicked()
                && let Some(midi) = self.current.as_ref().map(Saved::midi)
                && self.say(soundcraft::open(&midi)).is_some()
            {
                self.message = Some(("Opening in SoundCraft...".into(), false));
            }
            if ui.button("Save MIDI as...").clicked()
                && let Some(s) = &self.current
                && let Some(to) = rfd::FileDialog::new().add_filter("MIDI", &["mid"]).set_file_name(format!("{}.mid", s.id)).save_file()
            {
                // The dialog has asked about replacing.
                let r = library::export(s, &to, true);
                if let Some(p) = self.say(r) {
                    self.message = Some((format!("Saved {}", p.display()), false));
                }
            }
            if ui.button("Copy notes").clicked()
                && let Some(s) = &self.current
            {
                ui.ctx().copy_text(format!("{} ({} BPM)", s.tune.names(), s.tune.bpm));
                self.message = Some(("Copied".into(), false));
            }
        });
    }

    fn keys(&mut self, ctx: &egui::Context) {
        if ctx.wants_keyboard_input() {
            return;
        }
        let pressed = |k| ctx.input(|i| i.key_pressed(k) && i.modifiers.is_none());
        if pressed(Key::R) {
            self.toggle_recording(ctx);
        }
        if self.recorder.is_some() || self.working.is_some() {
            return;
        }
        if pressed(Key::Space) {
            self.play(true);
        }
        if pressed(Key::T) && self.current.is_some() {
            self.tap();
        }
        let count = self.current.as_ref().map_or(0, |s| s.tune.notes.len());
        if count == 0 {
            return;
        }
        if pressed(Key::ArrowRight) {
            self.chosen = Some(self.chosen.map_or(0, |i| (i + 1).min(count - 1)));
        }
        if pressed(Key::ArrowLeft) {
            self.chosen = Some(self.chosen.map_or(count - 1, |i| i.saturating_sub(1)));
        }
        let Some(i) = self.chosen else { return };
        for (key, by) in [(Key::ArrowUp, 1i8), (Key::ArrowDown, -1)] {
            if pressed(key) {
                self.edit(|s| {
                    let k = s.tune.notes[i].key.saturating_add_signed(by);
                    s.tune.set_key(i, k)
                });
            }
        }
        if pressed(Key::Delete) || pressed(Key::Backspace) {
            self.edit(|s| s.tune.remove(i));
            self.chosen = None;
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some(r) = self.working.as_ref().and_then(|w| w.try_recv().ok()) {
            self.working = None;
            if let Some(saved) = self.say(r) {
                self.show(saved);
            }
        }
        if let Some(e) = self.recorder.as_ref().and_then(Recorder::error) {
            self.recorder = None;
            self.message = Some((format!("The microphone stopped: {e}"), true));
        }
        if self.playing.as_ref().is_some_and(|p| p.player.done()) {
            self.playing = None;
        }
        if self.recorder.is_some() || self.playing.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(33));
        }
        let dropped = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone()));
        if let Some(p) = dropped.filter(|_| self.recorder.is_none() && self.working.is_none()) {
            self.hear_file(ctx, p);
        }
        self.keys(ctx);

        egui::SidePanel::left("tunes").default_width(215.0).frame(egui::Frame::new().fill(PANEL).inner_margin(12.0)).show(ctx, |ui| {
            ui.label(RichText::new("Your tunes").color(DIM));
            let busy = self.recorder.is_some() || self.working.is_some();
            let mut open = None;
            egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(ui.available_height() - 40.0).show(ui, |ui| {
                for id in &self.ids {
                    let here = self.current.as_ref().is_some_and(|s| s.id == *id);
                    if ui.add_enabled(!busy, egui::SelectableLabel::new(here, id)).clicked() {
                        open = Some(id.clone());
                    }
                }
            });
            if ui.button("Show folder").clicked() {
                let opener = if cfg!(windows) { "explorer" } else if cfg!(target_os = "macos") { "open" } else { "xdg-open" };
                let r = std::process::Command::new(opener).arg(self.library.root()).spawn();
                self.say(r.map_err(Into::into));
            }
            if let Some(id) = open {
                let r = self.library.get(&id);
                if let Some(s) = self.say(r) {
                    self.message = None;
                    self.show(s);
                }
            }
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(INK).inner_margin(18.0)).show(ctx, |ui| {
            self.header(ui);
            if let Some((text, bad)) = &self.message {
                ui.label(RichText::new(text).color(if *bad { Color32::from_rgb(0xff, 0x9a, 0x8f) } else { DIM }));
            }
            ui.add_space(6.0);
            if self.current.is_none() {
                ui.centered_and_justified(|ui| ui.label(RichText::new(if self.recorder.is_some() { "Listening. Press Stop when you're done." } else if self.working.is_some() { "" } else { "Press Record and hum a tune." }).size(20.0).color(DIM)));
                return;
            }
            ui.add_enabled_ui(self.recorder.is_none() && self.working.is_none(), |ui| {
                self.tempo_row(ui);
                let names = self.current.as_ref().map(|s| s.tune.names()).unwrap_or_default();
                let height = (ui.available_height() - 145.0).max(120.0);
                self.roll(ui, height);
                ui.label(RichText::new("Drag a note up or down to change it. Arrow keys and Delete work too.").small().color(DIM));
                egui::ScrollArea::vertical().max_height(44.0).show(ui, |ui| ui.add(egui::Label::new(RichText::new(names).monospace()).selectable(true).wrap()));
                self.actions(ui);
            });
        });
    }
}

fn main() -> eframe::Result {
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../../packaging/icon.png")).unwrap_or_default();
    let options = eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_title("Humcatch").with_inner_size([980.0, 620.0]).with_min_inner_size([680.0, 460.0]).with_icon(icon), ..Default::default() };
    eframe::run_native("Humcatch", options, Box::new(|cc| Ok(Box::new(App::new(cc, Library::open_default()?)))))
}
