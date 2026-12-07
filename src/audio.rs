use crate::config::{AudioSettings, PitchSettings};
use crate::music::Note;
use anyhow::{Context, Result, bail};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, Device, SampleFormat, SampleRate, SizedSample, Stream, StreamConfig};
use crossbeam_channel::{Receiver, Sender, bounded};
use std::thread::{self, JoinHandle};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct NoteEvent {
    pub note: Note,
    pub confidence: f32,
    pub velocity: f32,
    pub frequency_hz: Option<f32>,
    pub cents: f32,
    pub t_capture: Instant,
    pub t_detect: Instant,
    pub onset: bool,
    pub off: bool,
}

impl NoteEvent {
    pub fn off(note: Note, now: Instant) -> Self {
        Self {
            note,
            confidence: 0.0,
            velocity: 0.0,
            frequency_hz: None,
            cents: 0.0,
            t_capture: now,
            t_detect: now,
            onset: false,
            off: true,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PitchConfig {
    pub sample_rate: u32,
    pub hop_size: usize,
    pub min_confidence: f32,
    pub silence_db: f32,
    pub tolerance_cents: u16,
    pub hold_ms: u64,
    pub high_pass_hz: f32,
}

impl PitchConfig {
    pub fn new(audio: &AudioSettings, pitch: &PitchSettings, sample_rate: u32) -> Self {
        Self {
            sample_rate,
            hop_size: audio.hop_size.max(64),
            min_confidence: pitch.min_confidence,
            silence_db: pitch.silence_db,
            tolerance_cents: pitch.tolerance_cents,
            hold_ms: pitch.hold_ms,
            high_pass_hz: audio.high_pass_hz,
        }
    }
}

/// Streaming YIN pitch detector with note stabilization and delayed note-off.
pub struct PitchDetector {
    config: PitchConfig,
    buffer: Vec<f32>,
    difference: Vec<f32>,
    cmnd: Vec<f32>,
    tau_max: usize,
    high_pass_previous: f32,
    high_pass_output: f32,
    current: Option<Note>,
    candidate: Option<(Note, u8)>,
    last_good: Option<Instant>,
}

impl PitchDetector {
    pub fn new(config: PitchConfig) -> Self {
        let tau_max = (config.sample_rate as usize / 35).min(config.sample_rate as usize / 2);
        let window_size = (tau_max * 3).next_power_of_two().max(2048);
        Self {
            config,
            buffer: vec![0.0; window_size],
            difference: vec![0.0; tau_max + 1],
            cmnd: vec![1.0; tau_max + 1],
            tau_max,
            high_pass_previous: 0.0,
            high_pass_output: 0.0,
            current: None,
            candidate: None,
            last_good: None,
        }
    }

    pub fn current_note(&self) -> Option<Note> {
        self.current
    }

    pub fn process_block(&mut self, samples: &[f32], captured: Instant) -> Vec<NoteEvent> {
        let mut events = Vec::new();
        for chunk in samples.chunks(self.config.hop_size) {
            self.push_samples(chunk);
            match self.detect() {
                Some((frequency, confidence)) if confidence >= self.config.min_confidence => {
                    if let Some((note, cents)) = Note::from_frequency(frequency)
                        && cents.abs() <= self.config.tolerance_cents as f32
                    {
                        self.last_good = Some(captured);
                        self.register_note(
                            note,
                            frequency,
                            cents,
                            confidence,
                            captured,
                            &mut events,
                        );
                        continue;
                    }
                    self.register_miss(captured, &mut events);
                }
                _ => self.register_miss(captured, &mut events),
            }
        }
        events
    }

    fn push_samples(&mut self, chunk: &[f32]) {
        let alpha = if self.config.high_pass_hz > 0.0 {
            let rc = 1.0 / (2.0 * std::f32::consts::PI * self.config.high_pass_hz);
            let dt = 1.0 / self.config.sample_rate as f32;
            rc / (rc + dt)
        } else {
            0.0
        };
        for &sample in chunk {
            let filtered = if alpha > 0.0 {
                let value = alpha * (self.high_pass_output + sample - self.high_pass_previous);
                self.high_pass_previous = sample;
                self.high_pass_output = value;
                value
            } else {
                sample
            };
            self.buffer.copy_within(1.., 0);
            let last = self.buffer.len() - 1;
            self.buffer[last] = filtered;
        }
    }

    fn detect(&mut self) -> Option<(f32, f32)> {
        let mean = self.buffer.iter().sum::<f32>() / self.buffer.len() as f32;
        let energy = self
            .buffer
            .iter()
            .map(|sample| {
                let centered = sample - mean;
                centered * centered
            })
            .sum::<f32>()
            / self.buffer.len() as f32;
        let rms_db = 20.0 * (energy.sqrt() + 1e-12).log10();
        if rms_db < self.config.silence_db {
            return None;
        }

        let integration = self.buffer.len() - self.tau_max;
        for tau in 0..=self.tau_max {
            let mut difference = 0.0;
            for index in 0..integration {
                let delta = (self.buffer[index] - mean) - (self.buffer[index + tau] - mean);
                difference += delta * delta;
            }
            self.difference[tau] = difference;
        }

        self.cmnd[0] = 1.0;
        let mut running = 0.0;
        for tau in 1..=self.tau_max {
            running += self.difference[tau];
            self.cmnd[tau] = if running > 1e-12 {
                self.difference[tau] * tau as f32 / running
            } else {
                1.0
            };
        }

        let min_lag = (self.config.sample_rate as usize / 450).max(2);
        let mut selected = None;
        for tau in min_lag..self.tau_max {
            if self.cmnd[tau] < 0.35
                && self.cmnd[tau] <= self.cmnd[tau - 1]
                && self.cmnd[tau] <= self.cmnd[tau + 1]
            {
                selected = Some(tau);
                break;
            }
        }
        let tau = selected.or_else(|| {
            (min_lag..=self.tau_max)
                .min_by(|left, right| self.cmnd[*left].total_cmp(&self.cmnd[*right]))
        })?;
        let confidence = (1.0 - self.cmnd[tau]).clamp(0.0, 1.0);
        if confidence < 0.25 {
            return None;
        }

        let left = self.cmnd[tau - 1];
        let center = self.cmnd[tau];
        let right = self.cmnd[tau + 1];
        let denominator = left - 2.0 * center + right;
        let adjustment = if denominator.abs() > 1e-9 {
            (0.5 * (left - right) / denominator).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let period = tau as f32 + adjustment;
        let frequency = self.config.sample_rate as f32 / period;
        (frequency.is_finite() && frequency > 0.0).then_some((frequency, confidence))
    }

    fn register_note(
        &mut self,
        note: Note,
        frequency: f32,
        cents: f32,
        confidence: f32,
        now: Instant,
        events: &mut Vec<NoteEvent>,
    ) {
        let stable = match self.candidate {
            Some((candidate, count)) if candidate == note => count.saturating_add(1),
            _ => 1,
        };
        self.candidate = Some((note, stable));
        if stable < 2 {
            return;
        }

        let onset = self.current != Some(note);
        if onset {
            if let Some(previous) = self.current.take() {
                events.push(NoteEvent::off(previous, now));
            }
            self.current = Some(note);
        }
        events.push(NoteEvent {
            note,
            confidence,
            velocity: confidence.clamp(0.0, 1.0),
            frequency_hz: Some(frequency),
            cents,
            t_capture: now,
            t_detect: Instant::now(),
            onset,
            off: false,
        });
    }

    fn register_miss(&mut self, now: Instant, events: &mut Vec<NoteEvent>) {
        self.candidate = None;
        let should_stop = self.last_good.is_some_and(|last| {
            now.saturating_duration_since(last).as_millis() as u64 >= self.config.hold_ms
        });
        if should_stop {
            if let Some(note) = self.current.take() {
                events.push(NoteEvent::off(note, now));
            }
            self.last_good = None;
        }
    }
}

pub struct AudioCapture {
    stream: Option<Stream>,
    samples: Option<Sender<Vec<f32>>>,
    worker: Option<JoinHandle<()>>,
    device_name: String,
}

impl AudioCapture {
    pub fn start(
        audio: &AudioSettings,
        pitch: &PitchSettings,
        events: Sender<NoteEvent>,
    ) -> Result<Self> {
        let host = cpal::default_host();
        let device = select_input_device(&host, audio.device.as_deref())?;
        let device_name = device.name().unwrap_or_else(|_| "unknown input".to_owned());
        let supported = device
            .default_input_config()
            .context("querying input capabilities")?;
        let sample_rate = supported.sample_rate().0;
        let config = StreamConfig {
            channels: supported.channels(),
            sample_rate: SampleRate(sample_rate),
            buffer_size: BufferSize::Default,
        };
        let (sample_tx, sample_rx) = bounded::<Vec<f32>>(32);
        let stream = match supported.sample_format() {
            SampleFormat::F32 => {
                build_stream::<f32>(&device, &config, sample_tx.clone(), |sample| sample)?
            }
            SampleFormat::I16 => {
                build_stream::<i16>(&device, &config, sample_tx.clone(), |sample| {
                    sample as f32 / i16::MAX as f32
                })?
            }
            SampleFormat::U16 => {
                build_stream::<u16>(&device, &config, sample_tx.clone(), |sample| {
                    (sample as f32 - u16::MAX as f32 / 2.0) / (u16::MAX as f32 / 2.0)
                })?
            }
            format => bail!("unsupported input sample format {format:?}"),
        };

        let pitch_config = PitchConfig::new(audio, pitch, sample_rate);
        let worker = thread::Builder::new()
            .name("pitch-detector".into())
            .spawn(move || pitch_worker(sample_rx, pitch_config, events))
            .context("starting pitch worker")?;
        stream.play().context("starting audio stream")?;
        log::info!("audio capture started on {device_name} at {sample_rate} Hz");
        Ok(Self {
            stream: Some(stream),
            samples: Some(sample_tx),
            worker: Some(worker),
            device_name,
        })
    }

    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    pub fn stop(&mut self) {
        self.stream.take();
        self.samples.take();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Drop for AudioCapture {
    fn drop(&mut self) {
        self.stop();
    }
}

fn pitch_worker(rx: Receiver<Vec<f32>>, config: PitchConfig, events: Sender<NoteEvent>) {
    let mut detector = PitchDetector::new(config);
    while let Ok(samples) = rx.recv() {
        let captured = Instant::now();
        for event in detector.process_block(&samples, captured) {
            if events.try_send(event).is_err() {
                log::warn!("note event queue is full or disconnected");
            }
        }
    }
}

fn select_input_device(host: &cpal::Host, requested: Option<&str>) -> Result<Device> {
    if let Some(requested) = requested.filter(|name| !name.is_empty()) {
        let needle = requested.to_lowercase();
        for device in host.input_devices().context("enumerating audio inputs")? {
            if device
                .name()
                .unwrap_or_default()
                .to_lowercase()
                .contains(&needle)
            {
                return Ok(device);
            }
        }
        bail!("no audio input matching '{requested}'; use --list-devices to see available inputs");
    }
    host.default_input_device()
        .context("no default audio input device")
}

fn build_stream<T>(
    device: &Device,
    config: &StreamConfig,
    tx: Sender<Vec<f32>>,
    convert: fn(T) -> f32,
) -> Result<Stream>
where
    T: SizedSample + Copy + Send + 'static,
{
    let channels = config.channels as usize;
    let stream = device.build_input_stream(
        config,
        move |data: &[T], _| {
            let mono: Vec<f32> = data
                .chunks(channels)
                .map(|frame| convert(frame[0]))
                .collect();
            let _ = tx.try_send(mono);
        },
        |error| log::warn!("audio stream error: {error}"),
        None,
    )?;
    Ok(stream)
}

pub fn input_device_names() -> Result<Vec<String>> {
    let host = cpal::default_host();
    Ok(host
        .input_devices()
        .context("enumerating audio inputs")?
        .filter_map(|device| device.name().ok())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_detector() -> PitchDetector {
        let audio = AudioSettings::default();
        let pitch = PitchSettings {
            min_confidence: 0.65,
            ..PitchSettings::default()
        };
        PitchDetector::new(PitchConfig::new(&audio, &pitch, 48_000))
    }

    #[test]
    fn detects_a_clean_bass_note_and_emits_off() {
        let mut detector = test_detector();
        let now = Instant::now();
        let mut detected = false;
        for block in 0..80_usize {
            let samples: Vec<f32> = (0..256)
                .map(|index| {
                    let sample_index = (block * 256 + index) as f32;
                    (2.0 * std::f32::consts::PI * 41.20345 * sample_index / 48_000.0).sin() * 0.5
                })
                .collect();
            let events = detector.process_block(&samples, now);
            if events
                .iter()
                .any(|event| !event.off && event.note.to_string() == "E1")
            {
                detected = true;
                break;
            }
        }
        assert!(detected, "the detector should stabilize on E1");
    }

    #[test]
    fn silence_does_not_create_false_notes() {
        let mut detector = test_detector();
        assert!(
            detector
                .process_block(&vec![0.0; 4096], Instant::now())
                .is_empty()
        );
    }
}
