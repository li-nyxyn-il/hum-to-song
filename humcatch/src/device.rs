//! The microphone and the speakers.
use crate::tune::Tune;
use anyhow::{Context, Result, bail};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, traits::{DeviceTrait, HostTrait, StreamTrait}};
use std::sync::{Arc, Mutex, atomic::{AtomicUsize, Ordering}};
use std::time::Duration;

#[derive(Default)]
struct Heard {
    mono: Vec<f32>,
    error: Option<String>,
}

pub struct Recorder {
    _stream: cpal::Stream,
    heard: Arc<Mutex<Heard>>,
    pub rate: u32,
}

fn lock(m: &Mutex<Heard>) -> std::sync::MutexGuard<'_, Heard> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Recorder {
    pub fn start() -> Result<Recorder> {
        let device = cpal::default_host().default_input_device().context("no microphone was found")?;
        let config = device.default_input_config().context("the microphone can't be used (check Windows Settings > Privacy > Microphone)")?;
        let heard = Arc::new(Mutex::new(Heard::default()));
        let stream = match config.sample_format() {
            SampleFormat::F32 => input::<f32>(&device, &config.config(), &heard),
            SampleFormat::I16 => input::<i16>(&device, &config.config(), &heard),
            SampleFormat::U16 => input::<u16>(&device, &config.config(), &heard),
            SampleFormat::I32 => input::<i32>(&device, &config.config(), &heard),
            other => bail!("the microphone sends {other} samples, which isn't supported"),
        }?;
        stream.play().context("the microphone didn't start")?;
        Ok(Recorder { _stream: stream, heard, rate: config.sample_rate().0 })
    }

    pub fn seconds(&self) -> f32 {
        lock(&self.heard).mono.len() as f32 / self.rate as f32
    }

    /// The loudness of the last tenth of a second, in dB below full scale.
    pub fn level(&self) -> f32 {
        let h = lock(&self.heard);
        loudness(&h.mono[h.mono.len().saturating_sub(self.rate as usize / 10)..])
    }

    pub fn error(&self) -> Option<String> {
        lock(&self.heard).error.clone()
    }

    pub fn finish(self) -> (Vec<f32>, u32) {
        (std::mem::take(&mut lock(&self.heard).mono), self.rate)
    }
}

fn loudness(x: &[f32]) -> f32 {
    10.0 * (x.iter().map(|s| s * s).sum::<f32>() / x.len().max(1) as f32 + 1e-10).log10()
}

fn input<T: SizedSample + Send + 'static>(device: &cpal::Device, config: &cpal::StreamConfig, heard: &Arc<Mutex<Heard>>) -> Result<cpal::Stream>
where
    f32: FromSample<T>,
{
    let (channels, limit) = (usize::from(config.channels.max(1)), crate::audio::MAX_SECONDS * config.sample_rate.0 as usize);
    let (into, failed) = (heard.clone(), heard.clone());
    device
        .build_input_stream(
            config,
            move |data: &[T], _: &_| {
                let mut h = lock(&into);
                if h.mono.len() < limit {
                    h.mono.extend(data.chunks(channels).map(|f| f.iter().map(|s| f32::from_sample(*s)).sum::<f32>() / channels as f32));
                }
            },
            move |e| lock(&failed).error = Some(e.to_string()),
            None,
        )
        .context("the microphone can't be opened (another program may be using it)")
}

/// Decides when someone has finished humming: they were heard, then went quiet.
#[derive(Default)]
pub struct Finished {
    loudest: Option<f32>,
    quiet: f32,
}

impl Finished {
    const QUIET_SECONDS: f32 = 2.5;

    /// Takes the loudness over the last `seconds`; true once the tune is over.
    pub fn hears(&mut self, db: f32, seconds: f32) -> bool {
        if db > -45.0 {
            self.loudest = Some(self.loudest.map_or(db, |l| l.max(db)));
        }
        let Some(loudest) = self.loudest else { return false };
        self.quiet = if db < (loudest - 22.0).max(-50.0) { self.quiet + seconds } else { 0.0 };
        self.quiet >= Self::QUIET_SECONDS
    }
}

/// Records until the person stops humming, or for `max` seconds.
pub fn listen(max: f32) -> Result<(Vec<f32>, u32)> {
    let recorder = Recorder::start()?;
    let (step, mut finished) = (0.1, Finished::default());
    let began = std::time::Instant::now();
    while began.elapsed().as_secs_f32() < max {
        std::thread::sleep(Duration::from_secs_f32(step));
        if let Some(e) = recorder.error() {
            bail!("the microphone stopped: {e}");
        }
        if finished.hears(recorder.level(), step) {
            break;
        }
    }
    Ok(recorder.finish())
}

pub struct Player {
    _stream: cpal::Stream,
    at: Arc<AtomicUsize>,
    len: usize,
    rate: u32,
}

impl Player {
    pub fn start(mono: Vec<f32>, rate: u32) -> Result<Player> {
        let device = cpal::default_host().default_output_device().context("no speakers were found")?;
        let config = device.default_output_config().context("the speakers can't be used")?;
        let out_rate = config.sample_rate().0;
        let mono = Arc::new(crate::audio::resample(&mono, rate, out_rate));
        let (at, len) = (Arc::new(AtomicUsize::new(0)), mono.len());
        let stream = match config.sample_format() {
            SampleFormat::F32 => output::<f32>(&device, &config.config(), mono, &at),
            SampleFormat::I16 => output::<i16>(&device, &config.config(), mono, &at),
            SampleFormat::U16 => output::<u16>(&device, &config.config(), mono, &at),
            SampleFormat::I32 => output::<i32>(&device, &config.config(), mono, &at),
            other => bail!("the speakers want {other} samples, which isn't supported"),
        }?;
        stream.play().context("the speakers didn't start")?;
        Ok(Player { _stream: stream, at, len, rate: out_rate })
    }

    pub fn done(&self) -> bool {
        self.at.load(Ordering::Relaxed) >= self.len
    }

    pub fn seconds(&self) -> f32 {
        self.at.load(Ordering::Relaxed) as f32 / self.rate as f32
    }
}

fn output<T: SizedSample + FromSample<f32> + Send + 'static>(device: &cpal::Device, config: &cpal::StreamConfig, mono: Arc<Vec<f32>>, at: &Arc<AtomicUsize>) -> Result<cpal::Stream> {
    let (channels, at) = (usize::from(config.channels.max(1)), at.clone());
    device
        .build_output_stream(
            config,
            move |data: &mut [T], _: &_| {
                let from = at.fetch_add(data.len() / channels, Ordering::Relaxed);
                for (i, frame) in data.chunks_mut(channels).enumerate() {
                    frame.fill(T::from_sample(mono.get(from + i).copied().unwrap_or(0.0)));
                }
            },
            |_| {},
            None,
        )
        .context("the speakers can't be opened")
}

/// The tune on a soft built-in tone, for checking by ear.
pub fn render(tune: &Tune, rate: u32) -> Vec<f32> {
    let beat = 60.0 / tune.bpm;
    let mut out = vec![0.0f32; ((tune.beats() * beat + 0.3) * rate as f32) as usize];
    for n in &tune.notes {
        let hz = 440.0 * 2f32.powf((f32::from(n.key) - 69.0) / 12.0);
        let (from, length) = ((n.beat * beat * rate as f32) as usize, n.beats * beat);
        let loud = f32::from(n.velocity) / 127.0 * 0.4;
        for (i, s) in out.iter_mut().skip(from).take(((length + 0.08) * rate as f32) as usize).enumerate() {
            let t = i as f32 / rate as f32;
            let shape = (t / 0.01).min(1.0) * (1.0 - (t - length + 0.03) / 0.11).clamp(0.0, 1.0) * (-t * 0.9).exp();
            let turn = (t * hz).fract() * std::f32::consts::TAU;
            *s += loud * shape * (turn.sin() + 0.3 * (2.0 * turn).sin() + 0.1 * (3.0 * turn).sin());
        }
    }
    out
}
