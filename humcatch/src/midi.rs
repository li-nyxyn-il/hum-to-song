//! Standard MIDI Files.
use crate::tune::Tune;
use anyhow::{Result, anyhow};
use midly::{Format, Header, MetaMessage, MidiMessage, Smf, Timing, Track, TrackEvent, TrackEventKind};

/// Ticks per quarter note.
pub const PPQ: u16 = 960;

/// The tune as a MIDI file: its tempo, and one named track.
pub fn write(tune: &Tune, name: &str) -> Result<Vec<u8>> {
    let tick = |beats: f32| (f64::from(beats) * f64::from(PPQ)).round().max(0.0) as u32;
    // (tick, note off before note on, key, velocity)
    let mut events: Vec<(u32, bool, u8, u8)> = Vec::new();
    for (i, n) in tune.notes.iter().enumerate() {
        let start = tick(n.beat);
        let mut end = tick(n.beat + n.beats).max(start + 1);
        // One voice: rounding must not make two notes overlap.
        if let Some(next) = tune.notes.get(i + 1) {
            end = end.min(tick(next.beat)).max(start + 1);
        }
        events.push((start, true, n.key, n.velocity));
        events.push((end, false, n.key, 0));
    }
    events.sort_by_key(|e| (e.0, e.1));

    let meta = |m| TrackEvent { delta: 0.into(), kind: TrackEventKind::Meta(m) };
    let tempo = (60_000_000.0 / f64::from(tune.bpm)).round() as u32;
    let mut track: Track = vec![
        meta(MetaMessage::TrackName(name.as_bytes())),
        meta(MetaMessage::Tempo(tempo.into())),
        meta(MetaMessage::TimeSignature(4, 2, 24, 8)),
    ];
    let mut last = 0;
    for (at, on, key, velocity) in events {
        let (key, vel) = (key.min(127).into(), velocity.min(127).into());
        let message = if on { MidiMessage::NoteOn { key, vel } } else { MidiMessage::NoteOff { key, vel } };
        track.push(TrackEvent { delta: (at - last).into(), kind: TrackEventKind::Midi { channel: 0.into(), message } });
        last = at;
    }
    track.push(meta(MetaMessage::EndOfTrack));
    let smf = Smf { header: Header::new(Format::SingleTrack, Timing::Metrical(PPQ.into())), tracks: vec![track] };
    let mut out = Vec::new();
    smf.write_std(&mut out).map_err(|e| anyhow!("couldn't write the MIDI file: {e}"))?;
    Ok(out)
}
