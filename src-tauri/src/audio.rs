//! The microphone and the speakers, as the mono PCM16 gufo speaks.
//!
//! A device stream cannot move between threads on every system, so each one
//! lives on a thread of its own until its owner is dropped.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, StreamConfig};
use tokio::sync::mpsc as channel;

/// The rate of the audio `/v1/realtime` takes.
pub const RATE: u32 = 24_000;
/// How much audio travels in one piece. The server queues only so many
/// messages while it transcribes.
const CHUNK: usize = RATE as usize / 5 * 2;

/// Changes the rate of a signal that arrives in pieces.
struct Resampler {
    /// Input samples per output sample.
    step: f64,
    position: f64,
    pending: Vec<f32>,
}

impl Resampler {
    fn new(from: u32, to: u32) -> Self {
        Self {
            step: f64::from(from) / f64::from(to),
            position: 0.0,
            pending: Vec::new(),
        }
    }

    fn push(&mut self, input: &[f32], out: &mut Vec<f32>) {
        self.pending.extend_from_slice(input);
        // Averages neighbours first when lowering the rate, against aliasing.
        let width = (self.step.round() as usize).max(1);
        while self.position + (width as f64) < self.pending.len() as f64 {
            let at = self.position as usize;
            let fraction = (self.position - at as f64) as f32;
            let mean =
                |from: usize| self.pending[from..from + width].iter().sum::<f32>() / width as f32;
            let first = mean(at);
            out.push(first + (mean(at + 1) - first) * fraction);
            self.position += self.step;
        }
        let used = (self.position as usize).min(self.pending.len());
        self.pending.drain(..used);
        self.position -= used as f64;
    }
}

fn mono<T: Sample>(data: &[T], channels: usize) -> Vec<f32>
where
    f32: FromSample<T>,
{
    data.chunks(channels)
        .map(|frame| frame.iter().map(|s| f32::from_sample(*s)).sum::<f32>() / frame.len() as f32)
        .collect()
}

pub fn to_pcm16(samples: &[f32]) -> impl Iterator<Item = u8> {
    samples
        .iter()
        .flat_map(|s| ((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes())
}

/// Runs `open` on a new thread and keeps its stream until the sender returned
/// here is dropped; `closed` runs after the stream is gone.
fn hold<S: StreamTrait>(
    open: impl FnOnce() -> Result<S, String> + Send + 'static,
    closed: impl FnOnce() + Send + 'static,
) -> Result<mpsc::Sender<()>, String> {
    let (keep, dropped) = mpsc::channel::<()>();
    let (ready, opened) = mpsc::channel();
    std::thread::spawn(move || match open() {
        Ok(stream) => {
            let _ = ready.send(Ok(()));
            // Fails once the sender is gone.
            let _ = dropped.recv();
            drop(stream);
            closed();
        }
        Err(message) => {
            let _ = ready.send(Err(message));
        }
    });
    opened
        .recv_timeout(Duration::from_secs(10))
        .map_err(|_| "El dispositivo de audio no responde")??;
    Ok(keep)
}

/// The microphone, sending PCM16 at 24 kHz until it is dropped.
pub struct Recorder {
    _keep: mpsc::Sender<()>,
}

fn input<T: SizedSample>(
    device: &cpal::Device,
    config: StreamConfig,
    chunks: channel::UnboundedSender<Vec<u8>>,
    pending: Arc<Mutex<Vec<u8>>>,
) -> Result<cpal::Stream, cpal::Error>
where
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels).max(1);
    let mut resampler = Resampler::new(config.sample_rate, RATE);
    let mut samples = Vec::new();
    device.build_input_stream(
        config,
        move |data: &[T], _| {
            samples.clear();
            resampler.push(&mono(data, channels), &mut samples);
            let mut bytes = pending.lock().unwrap();
            bytes.extend(to_pcm16(&samples));
            while bytes.len() >= CHUNK {
                let rest = bytes.split_off(CHUNK);
                let _ = chunks.send(std::mem::replace(&mut bytes, rest));
            }
        },
        |error| eprintln!("Micrófono: {error}"),
        None,
    )
}

pub fn record(chunks: channel::UnboundedSender<Vec<u8>>) -> Result<Recorder, String> {
    let fail = |e: cpal::Error| format!("No se pudo usar el micrófono: {e}");
    // What does not fill a chunk yet, sent when the microphone closes.
    let pending = Arc::new(Mutex::new(Vec::new()));
    let (rest, last) = (pending.clone(), chunks.clone());
    let open = move || {
        let device = cpal::default_host()
            .default_input_device()
            .ok_or("No hay ningún micrófono")?;
        let supported = device.default_input_config().map_err(fail)?;
        let config = supported.config();
        let stream = match supported.sample_format() {
            SampleFormat::I16 => input::<i16>(&device, config, chunks, pending),
            SampleFormat::I32 => input::<i32>(&device, config, chunks, pending),
            SampleFormat::U8 => input::<u8>(&device, config, chunks, pending),
            SampleFormat::F32 => input::<f32>(&device, config, chunks, pending),
            other => return Err(format!("Formato de micrófono no admitido: {other}")),
        }
        .map_err(fail)?;
        stream.play().map_err(fail)?;
        Ok(stream)
    };
    let keep = hold(open, move || {
        let bytes = std::mem::take(&mut *rest.lock().unwrap());
        if !bytes.is_empty() {
            let _ = last.send(bytes);
        }
    })?;
    Ok(Recorder { _keep: keep })
}

/// Speakers that play PCM16 as it arrives. Dropping it cuts the sound.
pub struct Player {
    queue: Arc<Mutex<VecDeque<f32>>>,
    resampler: Resampler,
    device_rate: u32,
    _keep: mpsc::Sender<()>,
}

fn output<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: StreamConfig,
    queue: Arc<Mutex<VecDeque<f32>>>,
) -> Result<cpal::Stream, cpal::Error> {
    let channels = usize::from(config.channels).max(1);
    device.build_output_stream(
        config,
        move |data: &mut [T], _| {
            let mut queue = queue.lock().unwrap();
            for frame in data.chunks_mut(channels) {
                frame.fill(T::from_sample(queue.pop_front().unwrap_or(0.0)));
            }
        },
        |error| eprintln!("Altavoces: {error}"),
        None,
    )
}

impl Player {
    /// `rate` is that of the audio it will be given.
    pub fn open(rate: u32) -> Result<Self, String> {
        let fail = |e: cpal::Error| format!("No se pudo usar la salida de audio: {e}");
        let queue = Arc::new(Mutex::new(VecDeque::new()));
        let played = queue.clone();
        let (report, device_rate) = mpsc::channel();
        let open = move || {
            let device = cpal::default_host()
                .default_output_device()
                .ok_or("No hay salida de audio")?;
            let supported = device.default_output_config().map_err(fail)?;
            let config = supported.config();
            let _ = report.send(config.sample_rate);
            let stream = match supported.sample_format() {
                SampleFormat::I16 => output::<i16>(&device, config, played),
                SampleFormat::I32 => output::<i32>(&device, config, played),
                SampleFormat::U8 => output::<u8>(&device, config, played),
                SampleFormat::F32 => output::<f32>(&device, config, played),
                other => return Err(format!("Formato de salida no admitido: {other}")),
            }
            .map_err(fail)?;
            stream.play().map_err(fail)?;
            Ok(stream)
        };
        let keep = hold(open, || {})?;
        let device_rate = device_rate.recv().map_err(|e| e.to_string())?;
        Ok(Self {
            queue,
            resampler: Resampler::new(rate, device_rate),
            device_rate,
            _keep: keep,
        })
    }

    /// Queues mono PCM16.
    pub fn push(&mut self, pcm: &[u8]) {
        let samples: Vec<f32> = pcm
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| f32::from(i16::from_le_bytes(*pair)) / 32768.0)
            .collect();
        let mut out = Vec::new();
        self.resampler.push(&samples, &mut out);
        self.queue.lock().unwrap().extend(out);
    }

    /// Waits until what was queued has played; false if the device gave up.
    pub async fn drain(&self) -> bool {
        let left = self.queue.lock().unwrap().len();
        // A device that stopped taking audio must not hang the caller.
        let limit = Duration::from_secs(left as u64 / u64::from(self.device_rate.max(1)) + 5);
        tokio::time::timeout(limit, async {
            while !self.queue.lock().unwrap().is_empty() {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            // What the device still holds.
            tokio::time::sleep(Duration::from_millis(200)).await;
        })
        .await
        .is_ok()
    }
}

/// A WAV file of mono PCM16.
pub fn wav(rate: u32, pcm: &[u8]) -> Vec<u8> {
    let length = pcm.len() as u32;
    let mut file = Vec::with_capacity(44 + pcm.len());
    file.extend_from_slice(b"RIFF");
    file.extend_from_slice(&(36 + length).to_le_bytes());
    file.extend_from_slice(b"WAVEfmt ");
    file.extend_from_slice(&16u32.to_le_bytes());
    file.extend_from_slice(&1u16.to_le_bytes()); // PCM
    file.extend_from_slice(&1u16.to_le_bytes()); // mono
    file.extend_from_slice(&rate.to_le_bytes());
    file.extend_from_slice(&(rate * 2).to_le_bytes());
    file.extend_from_slice(&2u16.to_le_bytes());
    file.extend_from_slice(&16u16.to_le_bytes());
    file.extend_from_slice(b"data");
    file.extend_from_slice(&length.to_le_bytes());
    file.extend_from_slice(pcm);
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resample(from: u32, to: u32, input: &[f32], piece: usize) -> Vec<f32> {
        let mut resampler = Resampler::new(from, to);
        let mut out = Vec::new();
        for chunk in input.chunks(piece) {
            resampler.push(chunk, &mut out);
        }
        out
    }

    #[test]
    fn resamples_the_same_however_it_arrives() {
        let input: Vec<f32> = (0..4800).map(|i| (i as f32 / 50.0).sin()).collect();
        for (from, to) in [(48_000, 24_000), (44_100, 24_000), (24_000, 48_000)] {
            let whole = resample(from, to, &input, input.len());
            assert_eq!(whole, resample(from, to, &input, 137), "{from}->{to}");
            let expected = input.len() as f64 * f64::from(to) / f64::from(from);
            assert!((whole.len() as f64 - expected).abs() < 4.0, "{from}->{to}");
        }
    }

    #[test]
    fn mixes_to_mono_and_writes_wav() {
        assert_eq!(mono(&[1.0f32, 0.0, -1.0, -1.0], 2), [0.5, -1.0]);
        assert_eq!(
            to_pcm16(&[2.0, -1.0]).collect::<Vec<_>>(),
            [255, 127, 1, 128]
        );
        let file = wav(24_000, &[1, 2, 3, 4]);
        assert_eq!(file.len(), 48);
        assert_eq!(&file[24..28], 24_000u32.to_le_bytes());
    }
}
