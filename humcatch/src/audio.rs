//! Reading audio files and bringing them to one mono 16 kHz signal.
use anyhow::{Context, Result, bail};
use std::path::Path;
use symphonia::core::{audio::SampleBuffer, codecs::DecoderOptions, errors::Error, formats::FormatOptions, io::MediaSourceStream, meta::MetadataOptions, probe::Hint};

/// The rate everything is analysed at.
pub const RATE: u32 = 16_000;
/// A hum is short; this only stops a mistaken two-hour file from filling memory.
pub const MAX_SECONDS: usize = 600;

/// Decodes WAV, MP3, FLAC, OGG or M4A to mono at its own rate.
pub fn load(path: &Path) -> Result<(Vec<f32>, u32)> {
    let file = std::fs::File::open(path).with_context(|| format!("can't open {}", path.display()))?;
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let mut format = symphonia::default::get_probe()
        .format(&hint, stream, &FormatOptions::default(), &MetadataOptions::default())
        .with_context(|| format!("{} isn't audio this can read (WAV, MP3, FLAC, OGG and M4A work)", path.display()))?
        .format;
    let track = format.default_track().context("the file has no audio track")?;
    let id = track.id;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .context("this kind of audio isn't supported")?;
    let (mut mono, mut rate) = (Vec::new(), 0u32);
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            // The end of the file, or a file cut short: keep what was read.
            Err(Error::IoError(_)) => break,
            Err(e) => return Err(e).context("the audio is damaged"),
        };
        if packet.track_id() != id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(Error::DecodeError(_)) => continue,
            Err(Error::IoError(_)) => break,
            Err(e) => return Err(e).context("the audio is damaged"),
        };
        let spec = *decoded.spec();
        rate = spec.rate;
        let channels = spec.channels.count().max(1);
        let mut buf = SampleBuffer::<f32>::new(decoded.capacity() as u64, spec);
        buf.copy_interleaved_ref(decoded);
        mono.extend(buf.samples().chunks(channels).map(|f| f.iter().sum::<f32>() / channels as f32));
        if mono.len() > MAX_SECONDS * rate.max(1) as usize {
            bail!("the recording is longer than {} minutes", MAX_SECONDS / 60);
        }
    }
    if mono.is_empty() || rate == 0 {
        bail!("the file has no sound in it");
    }
    Ok((mono, rate))
}

/// Writes mono 16-bit WAV.
pub fn save_wav(path: &Path, mono: &[f32], rate: u32) -> Result<()> {
    let spec = hound::WavSpec { channels: 1, sample_rate: rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec)?;
    for s in mono {
        w.write_sample((s.clamp(-1.0, 1.0) * 32767.0) as i16)?;
    }
    Ok(w.finalize()?)
}

/// Band-limited resampling with a Hann-windowed sinc.
pub fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to || from == 0 || x.is_empty() {
        return x.to_vec();
    }
    let step = f64::from(from) / f64::from(to);
    let cutoff = (1.0 / step).min(1.0) * 0.92;
    let half = 12.0 / cutoff;
    (0..(x.len() as f64 / step) as usize)
        .map(|i| {
            let at = i as f64 * step;
            let (lo, hi) = ((at - half).ceil().max(0.0) as usize, ((at + half) as usize).min(x.len() - 1));
            let mut sum = 0.0;
            for (j, s) in x.iter().enumerate().take(hi + 1).skip(lo) {
                let d = j as f64 - at;
                let a = std::f64::consts::PI * d * cutoff;
                let sinc = if a.abs() < 1e-9 { 1.0 } else { a.sin() / a };
                sum += f64::from(*s) * sinc * cutoff * (0.5 + 0.5 * (std::f64::consts::PI * d / half).cos());
            }
            sum as f32
        })
        .collect()
}
