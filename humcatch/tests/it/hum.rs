//! A made-up hummer: vibrato, slides, breath, loose timing and imperfect tuning.
use std::f32::consts::TAU;

#[derive(Clone, Copy)]
pub struct Hum {
    pub bpm: f32,
    /// Semitones: vibrato depth, slide-in, steady offset, and drift over the whole tune.
    pub vibrato: f32,
    pub slide: f32,
    pub off: f32,
    pub drift: f32,
    /// How far timing strays, in seconds, and how far each note's pitch does, in semitones.
    pub loose: f32,
    pub sour: f32,
    pub noise: f32,
    /// The gap in the voice between notes, in seconds; 0 leaves only a dip in loudness.
    pub gap: f32,
    pub seed: u32,
}

pub const PLAIN: Hum = Hum { bpm: 100.0, vibrato: 0.0, slide: 0.0, off: 0.0, drift: 0.0, loose: 0.0, sour: 0.0, noise: 0.002, gap: 0.05, seed: 1 };

/// (MIDI key, beats)
pub type Score = [(u8, f32)];
pub const TWINKLE: &Score = &[(48, 1.), (48, 1.), (55, 1.), (55, 1.), (57, 1.), (57, 1.), (55, 2.), (53, 1.), (53, 1.), (52, 1.), (52, 1.), (50, 1.), (50, 1.), (48, 2.)];
pub const ODE: &Score = &[(64, 1.), (64, 1.), (65, 1.), (67, 1.), (67, 1.), (65, 1.), (64, 1.), (62, 1.), (60, 1.), (60, 1.), (62, 1.), (64, 1.), (64, 1.5), (62, 0.5), (62, 2.)];
/// Quick eighths, semitones and leaps in a minor key.
pub const MINOR: &Score = &[(57, 0.5), (59, 0.5), (60, 0.5), (62, 0.5), (64, 1.), (64, 1.), (65, 0.5), (64, 0.5), (62, 1.), (60, 0.5), (59, 0.5), (57, 1.), (52, 1.), (56, 1.), (57, 2.)];

pub fn sing(score: &Score, h: Hum, rate: u32) -> Vec<f32> {
    let sr = rate as f32;
    let mut seed = h.seed.wrapping_mul(2_654_435_761) | 1;
    let mut random = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed as f32 / u32::MAX as f32 * 2.0 - 1.0
    };
    let total: f32 = score.iter().map(|n| n.1).sum::<f32>() * 60.0 / h.bpm;
    let mut out: Vec<f32> = (0..(0.4 * sr) as usize).map(|_| random() * h.noise).collect();
    let mut phase = 0.0f32;
    for (key, beats) in score {
        let length = beats * 60.0 / h.bpm + random() * h.loose;
        let sour = random() * h.sour;
        for i in 0..(length * sr) as usize {
            let t = i as f32 / sr;
            let along = out.len() as f32 / sr / total;
            let pitch = f32::from(*key) + h.off + h.drift * along + sour + h.vibrato * (TAU * 5.5 * t).sin() * (t / 0.25).min(1.0) - h.slide * (-t / 0.045).exp();
            phase = (phase + 440.0 * 2f32.powf((pitch - 69.0) / 12.0) / sr).fract();
            let voiced = length - h.gap;
            let floor = if h.gap > 0.0 { 0.0 } else { 0.3 };
            let loud = (t / 0.03).min((voiced - t) / 0.05).clamp(floor, 1.0);
            let wave: f32 = [1.0, 0.7, 0.35, 0.2, 0.1].iter().zip(1..).map(|(a, n)| a * (TAU * phase * n as f32).sin()).sum();
            out.push(0.15 * loud * wave + random() * h.noise);
        }
    }
    out.extend((0..(0.5 * sr) as usize).map(|_| random() * h.noise));
    out
}
