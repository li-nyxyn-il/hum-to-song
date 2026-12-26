//! Saved tunes: one folder each, holding the recording, the notes and the MIDI file.
use crate::{audio, midi, tempo::Confidence, tune::{How, Tune}};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub struct Library {
    root: PathBuf,
}

pub struct Saved {
    pub id: String,
    pub dir: PathBuf,
    pub tune: Tune,
}

impl Saved {
    pub fn wav(&self) -> PathBuf {
        self.dir.join("hum.wav")
    }

    /// Named after the tune, since importers name the track or session after the file.
    pub fn midi(&self) -> PathBuf {
        self.dir.join(format!("{}.mid", self.id))
    }

    /// Hears the recording again, keeping or correcting its small steps. Notes changed by hand go
    /// back to what is heard; the snap and a tempo set by hand stay.
    pub fn rehear(&mut self, small_steps: bool) -> Result<()> {
        let (mono, rate) = audio::load(&self.wav())?;
        let bpm = (self.tune.bpm_confidence == Confidence::Set).then_some(self.tune.bpm);
        self.tune = Tune::hear(&mono, rate, How { bpm, snap: self.tune.snap, small_steps })?;
        Ok(())
    }

    /// Everything a script or an agent needs, with full paths.
    pub fn to_json(&self) -> Value {
        json!({
            "id": self.id,
            "summary": self.tune.names(),
            "tune": self.tune,
            "midi_path": self.midi(),
            "recording_path": self.wav(),
        })
    }
}

impl Library {
    /// `HUMCATCH_DIR`, or a Humcatch folder in Documents.
    pub fn open_default() -> Result<Library> {
        let root = match std::env::var_os("HUMCATCH_DIR") {
            Some(d) if !d.is_empty() => PathBuf::from(d),
            _ => dirs::document_dir().or_else(dirs::home_dir).context("can't find your Documents folder; set HUMCATCH_DIR")?.join("Humcatch"),
        };
        Library::open(root)
    }

    pub fn open(root: PathBuf) -> Result<Library> {
        std::fs::create_dir_all(&root).with_context(|| format!("can't create {}", root.display()))?;
        Ok(Library { root: std::path::absolute(root)? })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Hears an audio file and saves the result.
    pub fn transcribe(&self, file: &Path, name: Option<&str>, how: How) -> Result<Saved> {
        let (mono, rate) = audio::load(file)?;
        self.add(&mono, rate, name, how)
    }

    /// Hears a recording and saves the result. Nothing is saved when no notes are found.
    pub fn add(&self, mono: &[f32], rate: u32, name: Option<&str>, how: How) -> Result<Saved> {
        let base = match name {
            Some(n) => checked(n)?.to_owned(),
            None => chrono::Local::now().format("hum-%Y%m%d-%H%M%S").to_string(),
        };
        let tune = Tune::hear(mono, rate, how)?;
        let (id, dir) = (1..1000)
            .map(|i| if i == 1 { base.clone() } else { format!("{base}-{i}") })
            .find_map(|id| {
                let dir = self.root.join(&id);
                match std::fs::create_dir(&dir) {
                    Ok(()) => Some(Ok((id, dir))),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
                    Err(e) => Some(Err(e)),
                }
            })
            .context("too many tunes share that name")?
            .with_context(|| format!("can't save in {}", self.root.display()))?;
        let saved = Saved { id, dir, tune };
        audio::save_wav(&saved.wav(), mono, rate)?;
        self.save(&saved)?;
        Ok(saved)
    }

    /// Writes the notes and the MIDI file again after a change.
    pub fn save(&self, saved: &Saved) -> Result<()> {
        write_whole(&saved.midi(), &midi::write(&saved.tune, &saved.id)?)?;
        write_whole(&saved.dir.join("tune.json"), &serde_json::to_vec_pretty(&saved.tune)?)
    }

    /// A tune by its id, or the newest for `last`.
    pub fn get(&self, id: &str) -> Result<Saved> {
        let id = if id == "last" { self.ids()?.into_iter().next().context("no tunes are saved yet")? } else { checked(id)?.to_owned() };
        let dir = self.root.join(&id);
        let text = std::fs::read(dir.join("tune.json")).with_context(|| format!("there is no saved tune called {id}"))?;
        let tune = serde_json::from_slice(&text).with_context(|| format!("the saved tune {id} is damaged"))?;
        Ok(Saved { id, dir, tune })
    }

    /// Every saved tune's id, newest first.
    pub fn ids(&self) -> Result<Vec<String>> {
        let mut found: Vec<_> = std::fs::read_dir(&self.root)?
            .flatten()
            .filter_map(|e| {
                // The recording is never rewritten, so its time is when the tune was caught.
                let made = e.path().join("hum.wav").metadata().ok()?.modified().ok()?;
                e.path().join("tune.json").is_file().then_some(())?;
                Some((made, e.file_name().into_string().ok()?))
            })
            .collect();
        found.sort_by(|a, b| b.cmp(a));
        Ok(found.into_iter().map(|f| f.1).collect())
    }
}

/// Copies the tune's MIDI file, never over another file unless told to.
pub fn export(saved: &Saved, to: &Path, replace: bool) -> Result<PathBuf> {
    let to = std::path::absolute(to)?;
    if to.exists() && !replace {
        bail!("{} already exists", to.display());
    }
    write_whole(&to, &midi::write(&saved.tune, &saved.id)?)?;
    Ok(to)
}

/// Ids are folder names, so they can't lead anywhere else.
fn checked(name: &str) -> Result<&str> {
    let name = name.trim();
    let fine = |c: char| c.is_alphanumeric() || " -_".contains(c);
    if name.is_empty() || name.chars().count() > 80 || !name.chars().all(fine) || name == "last" {
        bail!("a tune's name can hold up to 80 letters, digits, spaces, - and _ (and can't be \"last\")");
    }
    let device = ["con", "prn", "aux", "nul"].iter().any(|d| name.eq_ignore_ascii_case(d))
        || (name.len() == 4 && ["com", "lpt"].iter().any(|d| name.to_ascii_lowercase().starts_with(d)));
    if device {
        bail!("Windows reserves the name {name}");
    }
    Ok(name)
}

/// Never leaves half a file behind.
fn write_whole(path: &Path, bytes: &[u8]) -> Result<()> {
    let part = path.with_extension("part");
    std::fs::write(&part, bytes).and_then(|()| std::fs::rename(&part, path)).with_context(|| format!("can't write {}", path.display()))
}
