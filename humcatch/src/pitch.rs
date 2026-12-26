//! Following the pitch of one voice: YIN candidates every 10 ms, then the smoothest path through them.
//! YIN: de Cheveigné and Kawahara, 2002. Choosing among candidates with Viterbi follows the idea of
//! pYIN (Mauch and Dixon, 2014).
use crate::audio::RATE;

/// Frames per second.
pub const FPS: f32 = 100.0;
const HOP: usize = (RATE as usize) / 100;
const WINDOW: usize = 512;
/// Lowest hum to highest whistle.
const MIN_HZ: f32 = 60.0;
const MAX_HZ: f32 = 2200.0;

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// MIDI pitch with a fraction, or none where nothing is sung.
    pub pitch: Option<f32>,
    /// Loudness in dB below full scale.
    pub db: f32,
}

fn to_midi(hz: f32) -> f32 {
    69.0 + 12.0 * (hz / 440.0).log2()
}

/// Lags at which the signal nearly repeats, as (MIDI pitch, how badly it repeats, 0 to 1).
fn candidates(x: &[f32], diff: &mut [f32]) -> Vec<(f32, f32)> {
    let (min_lag, max_lag) = ((RATE as f32 / MAX_HZ) as usize, diff.len() - 1);
    let mut running = 0.0;
    diff[0] = 1.0;
    for lag in 1..=max_lag {
        let d: f32 = x[..WINDOW].iter().zip(&x[lag..lag + WINDOW]).map(|(a, b)| (a - b) * (a - b)).sum();
        running += d;
        diff[lag] = if running > 0.0 { d * lag as f32 / running } else { 1.0 };
    }
    let mut out = Vec::new();
    for lag in min_lag..max_lag {
        let (a, b, c) = (diff[lag - 1], diff[lag], diff[lag + 1]);
        if b < 0.5 && b <= a && b < c {
            let bend = a - 2.0 * b + c;
            let shift = if bend > 1e-9 { (0.5 * (a - c) / bend).clamp(-0.5, 0.5) } else { 0.0 };
            // Twice the true period repeats just as well, so longer lags pay a little.
            let longer = (lag as f32 / min_lag as f32).log2() * 0.02;
            // The true low point lies between two lags, which matters for whistles only a few lags long.
            let least = (b - 0.25 * (a - c) * shift).max(0.0);
            out.push((to_midi(RATE as f32 / (lag as f32 + shift)), least + longer));
        }
    }
    out.sort_by(|a, b| a.1.total_cmp(&b.1));
    out.truncate(8);
    out
}

/// The pitch and loudness of `x` (mono, [`RATE`]) every 10 ms.
pub fn track(x: &[f32]) -> Vec<Frame> {
    let max_lag = (RATE as f32 / MIN_HZ) as usize;
    let reach = WINDOW + max_lag;
    let mut padded = vec![0.0; reach / 2];
    // Take out any constant offset, which would look like a perfect repeat.
    let mean = x.iter().sum::<f32>() / x.len().max(1) as f32;
    padded.extend(x.iter().map(|s| if s.is_finite() { s - mean } else { 0.0 }));
    padded.resize(padded.len() + reach, 0.0);
    let count = x.len() / HOP;

    let db: Vec<f32> = (0..count)
        .map(|i| {
            let (mid, half) = (i * HOP + reach / 2, 200);
            let power = padded[mid - half..mid + half].iter().map(|s| s * s).sum::<f32>() / (2 * half) as f32;
            10.0 * (power + 1e-10).log10()
        })
        .collect();
    let mut sorted = db.clone();
    sorted.sort_by(f32::total_cmp);
    let loud = sorted.get(count * 95 / 100).copied().unwrap_or(-100.0);
    // What is heard between phrases is the room, such as mains buzz, which has a pitch of its own.
    // Without pauses the quietest sound is still the voice, hence the upper limit.
    let room = sorted.get(count / 10).copied().unwrap_or(-100.0);
    let gate = (room + 6.0).clamp(loud - 32.0, loud - 20.0).max(-62.0);

    const UNVOICED: f32 = 0.38;
    const SWITCH: f32 = 0.25;
    let mut diff = vec![0.0; max_lag + 1];
    // Per frame: every state's pitch (none first), its best total cost and where that came from.
    let mut steps: Vec<Vec<(Option<f32>, f32, usize)>> = Vec::with_capacity(count);
    for (i, level) in db.iter().enumerate() {
        let found = if *level < gate { Vec::new() } else { candidates(&padded[i * HOP..i * HOP + reach], &mut diff) };
        let states = std::iter::once((None, UNVOICED)).chain(found.into_iter().map(|(p, c)| (Some(p), c)));
        let step = states
            .map(|(pitch, cost)| {
                let from = steps.last().into_iter().flatten().enumerate().map(|(k, (before, total, _))| {
                    let jump = match (before, pitch) {
                        (Some(a), Some(b)) => ((a - b).abs() * 0.04).min(0.6),
                        (None, None) => 0.0,
                        _ => SWITCH,
                    };
                    (total + jump, k)
                });
                let (total, k) = from.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((0.0, 0));
                (pitch, total + cost, k)
            })
            .collect();
        steps.push(step);
    }
    let mut at = steps.last().and_then(|s| (0..s.len()).min_by(|a, b| s[*a].1.total_cmp(&s[*b].1))).unwrap_or(0);
    let mut pitches = vec![None; count];
    for i in (0..count).rev() {
        let (pitch, _, from) = steps[i][at];
        pitches[i] = pitch;
        at = from;
    }
    pitches.into_iter().zip(db).map(|(pitch, db)| Frame { pitch, db }).collect()
}
