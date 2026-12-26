//! Finding the beat of a hum from when its notes start.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Confidence {
    Low,
    Medium,
    High,
    /// The person gave the tempo.
    Set,
}

pub const MIN_BPM: f32 = 40.0;
pub const MAX_BPM: f32 = 240.0;

/// How well gaps between notes fit a beat of `t` seconds: 0 is perfect.
fn misfit(gaps: &[f32], t: f32) -> f32 {
    gaps.iter()
        .map(|g| {
            // Lengths in beats, and how unusual each kind is in a simple tune.
            [(1.0, 0.0), (0.5, 0.15), (0.25, 0.9)]
                .into_iter()
                .map(|(unit, odd)| {
                    let beats = (g / t / unit).round().max(1.0) * unit;
                    // Timing slips grow with the length of the note.
                    let slip = (g - beats * t) / (0.03 + 0.05 * g);
                    (slip * slip).min(9.0) * 0.5 + odd + (beats - 1.0).max(0.0) * 0.08
                })
                .fold(f32::MAX, f32::min)
        })
        .sum::<f32>()
        / gaps.len() as f32
}

/// The tempo in beats per minute, from note starts in seconds.
pub fn estimate(starts: &[f32]) -> (f32, Confidence) {
    // A long pause between phrases says little about the beat.
    let gaps: Vec<f32> = starts.windows(2).map(|w| w[1] - w[0]).filter(|g| (0.06..4.0).contains(g)).collect();
    if gaps.len() < 2 {
        let bpm = gaps.first().map_or(100.0, |g| fold(60.0 / g));
        return (bpm.round(), Confidence::Low);
    }
    let score = |bpm: f32| misfit(&gaps, 60.0 / bpm) + 0.5 * (bpm / 100.0).log2().powi(2);
    let all: Vec<(f32, f32)> = (0..=280).map(|i| 50.0 + i as f32 * 0.5).map(|b| (b, score(b))).collect();
    let best = all.iter().copied().min_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((100.0, 9.0));
    // Average the beat over every gap, now that each one's length in beats is known.
    let t = 60.0 / best.0;
    let (mut time, mut beats) = (0.0, 0.0);
    for g in &gaps {
        let n = (g / t * 4.0).round().max(1.0) / 4.0;
        if (g - n * t).abs() < 0.2 * t {
            time += g;
            beats += n;
        }
    }
    let bpm = if beats > 0.0 { (60.0 * beats / time).clamp(MIN_BPM, MAX_BPM) } else { best.0 };
    // The best rival that isn't the same tempo or its half or double.
    let rival = all
        .iter()
        .filter(|(b, _)| {
            let r = (b / best.0).log2();
            (r - r.round()).abs() > 0.08
        })
        .map(|x| x.1)
        .fold(f32::MAX, f32::min);
    let lead = rival - best.1;
    let confidence = match gaps.len() {
        5.. if lead > 0.35 => Confidence::High,
        3.. if lead > 0.12 => Confidence::Medium,
        _ => Confidence::Low,
    };
    ((bpm * 10.0).round() / 10.0, confidence)
}

/// Brings a tempo into the usual range by doubling or halving.
fn fold(mut bpm: f32) -> f32 {
    while bpm < 70.0 {
        bpm *= 2.0;
    }
    while bpm >= 160.0 {
        bpm /= 2.0;
    }
    bpm
}

/// Start and length of each note in beats. With a `grid` (in beats) they land on it: each gap is
/// rounded on its own and the beat follows the singer, so one slow bar doesn't shift all the rest.
pub fn to_beats(notes: &[(f32, f32)], bpm: f32, grid: Option<f32>) -> Vec<(f32, f32)> {
    let mut t = 60.0 / bpm;
    let first = notes.first().map_or(0.0, |n| n.0);
    let Some(grid) = grid else {
        return notes.iter().map(|(s, e)| ((s - first) / t, (e - s) / t)).collect();
    };
    let mut out: Vec<(f32, f32)> = Vec::with_capacity(notes.len());
    let mut at = 0.0;
    for (i, (start, end)) in notes.iter().enumerate() {
        let gap = notes.get(i + 1).map(|n| n.0 - start);
        let step = gap.map(|g| ((g / t / grid).round() * grid).max(grid));
        // A note sung nearly up to the next one is meant to reach it.
        let length = match (gap, step) {
            (Some(g), Some(step)) if end - start > 0.65 * g => step,
            (_, step) => (((end - start) / t / grid).round() * grid).clamp(grid, step.unwrap_or(f32::MAX)),
        };
        out.push((at, length));
        if let (Some(g), Some(step)) = (gap, step) {
            at += step;
            let heard = (g / step).clamp(t * 0.9, t * 1.1);
            t = (t + 0.15 * (heard - t)).clamp(60.0 / bpm * 0.8, 60.0 / bpm * 1.25);
        }
    }
    out
}
