use crate::hum::{self, Hum, PLAIN, Score};
use humcatch::{midi, tempo::Confidence, tune::{How, Snap, Tune}};

const RATE: u32 = 16_000;

fn hear(score: &Score, h: Hum) -> Tune {
    Tune::hear(&hum::sing(score, h, RATE), RATE, How::default()).unwrap()
}

/// The things real humming does, each over several random singers, on three tunes.
#[test]
fn hears_imperfect_humming() {
    let kinds = [
        ("plain", PLAIN),
        ("vibrato and slides", Hum { vibrato: 0.4, slide: 1.5, ..PLAIN }),
        ("flat", Hum { off: -0.4, vibrato: 0.3, slide: 1.5, loose: 0.02, ..PLAIN }),
        ("sharp", Hum { off: 0.35, vibrato: 0.2, slide: 1.0, loose: 0.02, ..PLAIN }),
        ("drifting flat", Hum { drift: -0.8, vibrato: 0.2, slide: 1.5, loose: 0.02, ..PLAIN }),
        ("a little sour, noisy room", Hum { sour: 0.2, vibrato: 0.2, slide: 1.0, loose: 0.03, noise: 0.012, ..PLAIN }),
        ("no gaps between notes", Hum { gap: 0.0, vibrato: 0.2, slide: 0.5, loose: 0.02, ..PLAIN }),
        ("slower", Hum { bpm: 76.0, vibrato: 0.3, slide: 1.0, loose: 0.02, ..PLAIN }),
        ("faster", Hum { bpm: 132.0, vibrato: 0.2, slide: 0.7, loose: 0.02, ..PLAIN }),
    ];
    let mut wrong = Vec::new();
    for (tune, score) in [("twinkle", hum::TWINKLE), ("ode", hum::ODE), ("minor", hum::MINOR)] {
        for (kind, h) in kinds {
            for seed in 1..=4 {
                let t = hear(score, Hum { seed, ..h });
                let heard: Vec<_> = t.notes.iter().map(|n| (n.key, n.beats)).collect();
                let keys = |s: &[(u8, f32)]| s.iter().map(|n| n.0).collect::<Vec<_>>();
                if keys(&heard) != keys(score) {
                    wrong.push(format!("{tune}, {kind} #{seed}: notes {:?}", keys(&heard)));
                } else if (t.bpm / h.bpm - 1.0).abs() > 0.04 {
                    wrong.push(format!("{tune}, {kind} #{seed}: {} BPM, sung at {}", t.bpm, h.bpm));
                } else if heard[..heard.len() - 1] != score[..score.len() - 1] {
                    // The last note's length is only as long as it was held.
                    wrong.push(format!("{tune}, {kind} #{seed}: lengths {heard:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{} of 108 wrong:\n{}", wrong.len(), wrong.join("\n"));
}

#[test]
fn low_voices_and_whistles_keep_their_octave() {
    for shift in [-10i8, 12, 36] {
        let score: Vec<_> = hum::TWINKLE.iter().map(|(k, b)| (k.checked_add_signed(shift).unwrap(), *b)).collect();
        let t = hear(&score, Hum { vibrato: 0.2, slide: 0.7, ..PLAIN });
        assert_eq!(t.notes.iter().map(|n| n.key).collect::<Vec<_>>(), score.iter().map(|n| n.0).collect::<Vec<_>>(), "shifted {shift}");
    }
}

#[test]
fn names_the_key_and_the_tuning() {
    let t = hear(hum::TWINKLE, Hum { off: -0.3, ..PLAIN });
    assert_eq!(t.likely_key.as_deref(), Some("C major"));
    assert!((-40..=-20).contains(&t.tuning_cents), "{}", t.tuning_cents);
    assert!(t.names().starts_with("C3 C3 G3"));
    // It pauses on D, but its notes are C major's.
    assert_eq!(hear(hum::ODE, PLAIN).likely_key.as_deref(), Some("C major"));
    assert_eq!(hear(hum::MINOR, PLAIN).likely_key.as_deref(), Some("A minor"));
}

#[test]
fn sound_without_a_tune_is_refused() {
    let mut noise = hum::sing(&[], Hum { noise: 0.2, ..PLAIN }, RATE);
    noise.extend(noise.clone());
    for x in [vec![], vec![0.0; 100], vec![0.0; RATE as usize], vec![0.7; RATE as usize], vec![f32::NAN; RATE as usize], noise] {
        let r = Tune::hear(&x, RATE, How::default());
        assert!(r.is_err(), "{:?}", r.map(|t| t.names()));
    }
}

#[test]
fn one_note_is_a_tune_of_low_confidence() {
    let t = hear(&[(60, 2.0)], PLAIN);
    assert_eq!((t.names().as_str(), t.bpm_confidence, t.likely_key), ("C4", Confidence::Low, None));
}

#[test]
fn a_given_tempo_is_kept_and_snap_off_keeps_the_timing() {
    let x = hum::sing(hum::ODE, Hum { loose: 0.03, ..PLAIN }, RATE);
    let mut t = Tune::hear(&x, RATE, How { bpm: Some(50.0), snap: Snap::Off, ..How::default() }).unwrap();
    assert_eq!((t.bpm, t.bpm_confidence), (50.0, Confidence::Set));
    for n in &t.notes {
        assert!((n.beat * 60.0 / 50.0 - (n.start - t.notes[0].start)).abs() < 0.001);
    }
    t.set_snap(Snap::Eighth);
    assert!(t.notes.iter().all(|n| (n.beat * 2.0).fract() == 0.0 && n.beats >= 0.5));
    assert!(t.set_bpm(f32::NAN).is_err() && t.set_bpm(0.0).is_err());
    assert_eq!(t.bpm, 50.0);
}

#[test]
fn midi_reads_back_as_the_tune() {
    let t = hear(hum::ODE, PLAIN);
    let bytes = midi::write(&t, "ode").unwrap();
    let smf = midly::Smf::parse(&bytes).unwrap();
    let (mut at, mut on, mut notes, mut tempo) = (0u32, None, Vec::new(), 0);
    for e in &smf.tracks[0] {
        at += e.delta.as_int();
        match e.kind {
            midly::TrackEventKind::Midi { message: midly::MidiMessage::NoteOn { key, .. }, .. } => {
                assert_eq!(on, None, "two notes at once");
                on = Some((key.as_int(), at));
            }
            midly::TrackEventKind::Midi { message: midly::MidiMessage::NoteOff { key, .. }, .. } => {
                let (k, from) = on.take().unwrap();
                assert_eq!(k, key.as_int());
                notes.push((k, from as f32 / 960.0, (at - from) as f32 / 960.0));
            }
            midly::TrackEventKind::Meta(midly::MetaMessage::Tempo(us)) => tempo = us.as_int(),
            _ => {}
        }
    }
    assert_eq!(notes, t.notes.iter().map(|n| (n.key, n.beat, n.beats)).collect::<Vec<_>>());
    assert!((60e6 / f64::from(tempo) - f64::from(t.bpm)).abs() < 0.01);
}

/// From a real hum: it slid up from a semitone below for 0.15 s, too long for the note finder to
/// see as a slide. A step that long inside a phrase, or a whole tone, is still a note.
#[test]
fn finding_the_first_note_is_not_a_note() {
    let found = |line: &[(f32, usize)]| {
        let frames: Vec<_> = line.iter().flat_map(|(p, n)| vec![humcatch::pitch::Frame { pitch: Some(*p), db: -40.0 }; *n]).collect();
        humcatch::notes::find(&frames, false).iter().map(|n| (n.pitch.round() as i32, (n.start * 100.0).round() as i32)).collect::<Vec<_>>()
    };
    assert_eq!(found(&[(50.7, 15), (51.8, 79)]), [(52, 0)]);
    assert_eq!(found(&[(56.2, 15), (54.9, 25), (53.1, 21)]), [(55, 0), (53, 40)]);
    assert_eq!(found(&[(52.0, 40), (51.0, 15), (52.0, 40)]).len(), 3);
    assert_eq!(found(&[(50.0, 15), (52.0, 40)]).len(), 2);
}

/// From a three-minute song: mains buzz between phrases had a pitch and became notes, consonants
/// became notes octaves away, and the same line came out in a different key from verse to verse.
#[test]
fn every_verse_of_a_song_comes_out_the_same() {
    let mut x = Vec::new();
    for seed in 1..=6 {
        x.extend(hum::sing(hum::ODE, Hum { off: -0.42, sour: 0.25, vibrato: 0.3, slide: 1.0, loose: 0.02, seed, ..PLAIN }, RATE));
        x.extend(hum::sing(&[(95, 0.2)], Hum { gap: 0.0, ..PLAIN }, RATE));
    }
    for (i, s) in x.iter_mut().enumerate() {
        *s += 0.008 * (i as f32 * 120.0 / RATE as f32 * std::f32::consts::TAU).sin();
    }
    let t = Tune::hear(&x, RATE, How::default()).unwrap();
    let verse: Vec<_> = hum::ODE.iter().map(|n| n.0).collect();
    assert_eq!(t.notes.iter().map(|n| n.key).collect::<Vec<_>>(), verse.repeat(6));
}

#[test]
fn a_sweep_between_notes_is_not_a_note_but_a_quick_step_is() {
    let count = |middle: &dyn Fn(usize) -> f32| {
        let line = (0..40).map(|_| 48.0).chain((0..16).map(middle)).chain((0..40).map(|_| 55.0));
        humcatch::notes::find(&line.map(|p| humcatch::pitch::Frame { pitch: Some(p), db: -40.0 }).collect::<Vec<_>>(), false).len()
    };
    assert_eq!(count(&|i| 49.5 + i as f32 * 0.25), 2);
    assert_eq!(count(&|_| 52.0), 3);
}

/// From a real song: held endings that sink a third of a semitone, on the edge between two keys.
#[test]
fn small_steps_are_corrected_unless_wanted() {
    use humcatch::{notes, pitch::Frame};
    let keys = |held: &[(f32, usize)], small_steps: bool| {
        // C, G and F first, so that the scale is known.
        let tune = [(48.0, 40), (55.0, 40), (53.0, 40)];
        let line = tune.iter().chain(held).flat_map(|(p, n)| (0..*n).map(move |i| p + 0.25 * (i as f32 * 0.35).sin()).map(Some).chain([None; 5]));
        let frames: Vec<_> = line.map(|pitch| Frame { pitch, db: -20.0 }).collect();
        let guide = notes::find(&frames, false);
        let sung = notes::find(&frames, small_steps);
        let (keys, _) = notes::to_keys(&sung, small_steps.then_some(&guide[..]));
        notes::join(sung, keys)[3..].iter().map(|n| n.1).collect::<Vec<_>>()
    };
    let sinking = [(52.0, 80), (52.45, 60), (52.0, 60)];
    assert_eq!(keys(&sinking, false), [52, 52, 52]);
    assert_eq!(keys(&sinking, true), [52, 53, 52]);
    // Too short to be meant.
    assert_eq!(keys(&[(52.0, 80), (52.45, 15), (52.0, 60)], true), [52, 52, 52]);
}
