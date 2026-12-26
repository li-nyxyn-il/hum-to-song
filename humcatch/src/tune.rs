//! The result: a tune with its notes, tempo and likely key.
use crate::{audio, notes, pitch, tempo};
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use tempo::Confidence;

const NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// A key's name; middle C (60) is C4.
pub fn key_name(key: u8) -> String {
    format!("{}{}", NAMES[usize::from(key % 12)], i32::from(key / 12) - 1)
}

/// How closely notes are moved to the beat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, clap::ValueEnum)]
#[serde(rename_all = "lowercase")]
pub enum Snap {
    /// Exactly as sung
    Off,
    /// Quarter notes
    Quarter,
    /// Eighth notes
    Eighth,
    /// Sixteenth notes
    #[default]
    Sixteenth,
}

impl Snap {
    pub const ALL: [Snap; 4] = [Snap::Off, Snap::Quarter, Snap::Eighth, Snap::Sixteenth];

    pub fn grid(self) -> Option<f32> {
        match self {
            Snap::Off => None,
            Snap::Quarter => Some(1.0),
            Snap::Eighth => Some(0.5),
            Snap::Sixteenth => Some(0.25),
        }
    }
}

/// Three decimals: 96.8 rather than 96.80000305.
pub fn short<S: serde::Serializer>(x: &f32, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_f64((f64::from(*x) * 1000.0).round() / 1000.0)
}

/// What to go by when hearing a tune.
#[derive(Clone, Copy, Debug, Default, clap::Args, Deserialize)]
#[serde(default)]
pub struct How {
    /// The tempo, if you know it (otherwise it is estimated)
    #[arg(long)]
    pub bpm: Option<f32>,
    /// How closely notes are moved to the beat
    #[arg(long, value_enum, default_value_t)]
    pub snap: Snap,
    /// Keep small steps in pitch as notes instead of correcting them
    #[arg(long)]
    pub small_steps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Note {
    /// The MIDI key, 0 to 127.
    pub key: u8,
    pub name: String,
    /// When it was sung, in seconds from the start of the recording.
    #[serde(serialize_with = "short")]
    pub start: f32,
    #[serde(serialize_with = "short")]
    pub end: f32,
    /// Where it falls in the tune, in beats from the first note.
    #[serde(serialize_with = "short")]
    pub beat: f32,
    #[serde(serialize_with = "short")]
    pub beats: f32,
    pub velocity: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Tune {
    #[serde(serialize_with = "short")]
    pub bpm: f32,
    pub bpm_confidence: Confidence,
    /// Such as "C major", or "C major or A minor" when both fit.
    pub likely_key: Option<String>,
    pub snap: Snap,
    /// Small steps in pitch were kept as notes rather than corrected.
    #[serde(default)]
    pub small_steps: bool,
    /// How far from concert pitch the voice was, in hundredths of a semitone.
    pub tuning_cents: i32,
    pub notes: Vec<Note>,
}

impl Tune {
    /// Hears the tune in a mono recording.
    pub fn hear(mono: &[f32], rate: u32, how: How) -> Result<Tune> {
        let frames = pitch::track(&audio::resample(mono, rate, audio::RATE));
        let hear = |small_steps| notes::drop_blips(notes::find(&frames, small_steps));
        let guide = how.small_steps.then(|| hear(false));
        let sung = hear(how.small_steps);
        if sung.is_empty() {
            bail!("no hummed notes found: the recording is silent, too quiet or has no clear pitch");
        }
        let (keys, off) = notes::to_keys(&sung, guide.as_deref());
        let off = off.iter().sum::<f32>() / off.len().max(1) as f32;
        let loudest = sung.iter().map(|n| n.db).fold(f32::MIN, f32::max);
        let notes = notes::join(sung, keys)
            .into_iter()
            .map(|(n, key)| Note {
                key,
                name: key_name(key),
                start: n.start,
                end: n.end,
                beat: 0.0,
                beats: 0.0,
                velocity: (104.0 + 2.5 * (n.db - loudest)).clamp(45.0, 104.0) as u8,
            })
            .collect();
        let mut tune = Tune { bpm: 0.0, bpm_confidence: Confidence::Low, likely_key: None, snap: how.snap, small_steps: how.small_steps, tuning_cents: (off * 100.0).round() as i32, notes };
        match how.bpm {
            Some(b) => tune.set_bpm(b)?,
            None => {
                (tune.bpm, tune.bpm_confidence) = tempo::estimate(&tune.notes.iter().map(|n| n.start).collect::<Vec<_>>());
                tune.refresh();
            }
        }
        Ok(tune)
    }

    pub fn set_bpm(&mut self, bpm: f32) -> Result<()> {
        if !(tempo::MIN_BPM..=tempo::MAX_BPM).contains(&bpm) {
            bail!("the tempo must be between {} and {} BPM", tempo::MIN_BPM, tempo::MAX_BPM);
        }
        self.bpm = bpm;
        self.bpm_confidence = Confidence::Set;
        self.refresh();
        Ok(())
    }

    pub fn set_snap(&mut self, snap: Snap) {
        self.snap = snap;
        self.refresh();
    }

    pub fn set_key(&mut self, index: usize, key: u8) -> Result<()> {
        let count = self.notes.len();
        let Some(note) = self.notes.get_mut(index) else { bail!("there is no note {}: the tune has {count}", index + 1) };
        note.key = key.min(127);
        self.refresh();
        Ok(())
    }

    pub fn remove(&mut self, index: usize) -> Result<()> {
        if index >= self.notes.len() || self.notes.len() == 1 {
            bail!("can't remove note {}: the tune has {}", index + 1, self.notes.len());
        }
        self.notes.remove(index);
        self.refresh();
        Ok(())
    }

    /// Works out everything that follows from the sung times, keys, tempo and snap.
    fn refresh(&mut self) {
        let times: Vec<_> = self.notes.iter().map(|n| (n.start, n.end)).collect();
        for (n, (beat, beats)) in self.notes.iter_mut().zip(tempo::to_beats(&times, self.bpm, self.snap.grid())) {
            (n.beat, n.beats, n.name) = (beat, beats, key_name(n.key));
        }
        self.likely_key = likely_key(&self.notes);
    }

    pub fn beats(&self) -> f32 {
        self.notes.iter().map(|n| n.beat + n.beats).fold(0.0, f32::max)
    }

    /// The note names on one line.
    pub fn names(&self) -> String {
        self.notes.iter().map(|n| n.name.as_str()).collect::<Vec<_>>().join(" ")
    }
}

/// The key whose usual mix of notes is closest (Temperley's profiles,
/// counted from the Kostka-Payne corpus), or none when
/// there are too few different notes to say.
fn likely_key(notes: &[Note]) -> Option<String> {
    const MAJOR: [f32; 12] = [0.748, 0.060, 0.488, 0.082, 0.670, 0.460, 0.096, 0.715, 0.104, 0.366, 0.057, 0.400];
    const MINOR: [f32; 12] = [0.712, 0.084, 0.474, 0.618, 0.049, 0.460, 0.105, 0.747, 0.404, 0.067, 0.133, 0.330];
    let mut heard = [0.0f32; 12];
    for n in notes {
        heard[usize::from(n.key % 12)] += n.beats;
    }
    // A tune tends to come to rest on its home note.
    if let Some(last) = notes.last() {
        heard[usize::from(last.key % 12)] += 0.5;
    }
    if heard.iter().filter(|h| **h > 0.0).count() < 4 {
        return None;
    }
    let match_with = |profile: &[f32; 12], home: usize| {
        let (ma, mb) = (heard.iter().sum::<f32>() / 12.0, profile.iter().sum::<f32>() / 12.0);
        let (mut ab, mut aa, mut bb) = (0.0, 0.0, 0.0);
        for (i, p) in profile.iter().enumerate() {
            let (a, b) = (heard[(i + home) % 12] - ma, p - mb);
            (ab, aa, bb) = (ab + a * b, aa + a * a, bb + b * b);
        }
        ab / (aa * bb).sqrt().max(1e-9)
    };
    let mut keys: Vec<_> = (0..12).flat_map(|h| [(match_with(&MAJOR, h), h, "major"), (match_with(&MINOR, h), h, "minor")]).collect();
    keys.sort_by(|a, b| b.0.total_cmp(&a.0));
    // A short tune often fits two keys about equally well: say so.
    let close = keys.iter().take(2).take_while(|k| keys[0].0 - k.0 < 0.05);
    Some(close.map(|(_, h, mode)| format!("{} {mode}", NAMES[*h])).collect::<Vec<_>>().join(" or "))
}
