use crate::config::AudioSettings;
use crate::music::Note;
use crate::telemetry::{EventLogger, LatencyTracker};
use anyhow::{Context, Result};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    SampleFormat, Stream, StreamConfig,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Represents a note-on event produced by the pitch detector.
#[derive(Debug, Clone)]
pub struct NoteEvent {
    pub note: Note,
    pub midi: u8,
    pub confidence: f32,
    pub velocity: f32,
    pub onset: bool,
    pub off: bool,
    pub t_capture: Instant,
    pub t_detect: Instant,
}

/// Configuration for the audio capture system.
#[derive(Debug, Clone)]
pub struct PitchConfig {
    pub sample_rate: u32,
    pub hop_size: usize,
    pub min_confidence: f32,
    pub silence_db: f32,
}

/// A monophonic pitch detector that uses a simple autocorrelation / YIN algorithm.
///
/// The hot‑path (`process_block`) must stay allocation‑light; buffers are reused
/// across calls.
pub struct PitchDetector {
    cfg: PitchConfig,
    sample_rate: u32,
    hop_size: usize,
    silence_threshold: f32,
    buf: Vec<f32>,
    last_note: Option<Note>,
    last_midi: u8,
    last_confidence: f32,
    last_onset: bool,
}

impl PitchConfig {
    pub fn from_settings(settings: &AudioSettings) -> Self {
        Self {
            sample_rate: settings.sample_rate,
            hop_size: settings.hop_size.max(64),
            min_confidence: settings.pitch.min_confidence,
            silence_db: settings.pitch.silence_db,
        }
    }
}

impl Default for PitchConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000,
            hop_size: 256,
            min_confidence: 0.8,
            silence_db: -45.0,
        }
    }
}

impl PitchDetector {
    pub fn new(cfg: PitchConfig, logger: Option<&EventLogger>) -> Self {
        let logger = logger.map(|l| l.clone()).transpose().unwrap_or_default();
        Self::new_with_logger(cfg, logger)
    }

    pub fn new_with_logger(cfg: PitchConfig, logger: EventLogger) -> Self {
        let sample_rate = cfg.sample_rate;
        let hop_size = cfg.hop_size;
        let silence_threshold = 10.0_f32.powf(cfg.silence_db / 20.0); // linear from dB
        Self {
            cfg,
            sample_rate,
            hop_size,
            silence_threshold,
            buf: Vec::with_capacity(hop_size * 4),
            last_note: None,
            last_midi: 0,
            last_confidence: 0.0,
            last_onset: false,
        }
    }

    /// Process a block of audio samples. Returns any detected note events.
    pub fn process_block(&mut self, samples: &[f32]) -> Vec<NoteEvent> {
        let hop = self.hop_size;
        if samples.len() < hop {
            return Vec::new();
        }

        // Rolling buffer for stable low‑note detection.
        let mut buf = self.buf.as_mut_slice();
        // Append new samples, rolling over if necessary.
        for (i, &s) in samples.iter().take(hop).enumerate() {
            if i < buf.len() {
                buf[i] = s;
            } else {
                buf.push(s);
            }
        }
        // If we need more space, extend.
        if buf.len() < hop {
            buf.resize(hop, 0.0);
        }

        // Simple RMS check for silence.
        let rms = (buf.iter().map(|&x| x * x).sum::<f32>() / buf.len() as f32).sqrt();
        if rms < self.silence_threshold {
            // Silence: emit off if we had a note.
            let mut events = Vec::new();
            if let Some(last) = self.last_note {
                events.push(NoteEvent {
                    note: last,
                    midi: last.midi(),
                    confidence: 0.0,
                    velocity: 0.0,
                    onset: false,
                    off: true,
                    t_capture: Instant::now(),
                    t_detect: Instant::now(),
                });
                self.last_note = None;
            }
            return events;
        }

        // Autocorrelation based pitch detection (very lightweight YIN‑ish).
        let x: Vec<f32> = buf.iter().map(|&v| v - buf.iter().map(|&v| v).sum::<f32>() / buf.len() as f32).collect();
        let mut corr: Vec<f32> = Vec::with_capacity(x.len());
        for lag in 0..x.len() {
            let mut sum = 0.0f32;
            let mut count = 0usize;
            for (i, &xi) in x.iter().enumerate() {
                if i + lag < x.len() {
                    sum += xi * x[i + lag];
                    count += 1;
                }
            }
            if count > 0 {
                corr.push(sum / count as f32);
            } else {
                corr.push(0.0);
            }
        }

        // Normalize.
        let mut norm = corr[0];
        for &c in &corr {
            if c > norm { norm = c; }
        }
        if norm <= 1e-9 { return Vec::new(); }
        for c in &mut corr { *c /= norm; }

        // Bass range: ~E1 (41 Hz) to ~G4 (392 Hz).
        // At sample_rate 48 kHz and hop_size 256, the period in samples maps to frequency.
        let min_lag = (self.sample_rate as f32 / 450.0).max(1.0) as usize;
        let max_lag = (self.sample_rate as f32 / 35.0).min(x.len() as f32 - 1.0) as usize;
        if max_lag <= min_lag { return Vec::new(); }

        // Find peak in the bass region, ignore low confidence.
        let region = &corr[min_lag..=max_lag];
        let mut peak_idx = 0usize;
        let mut peak_val = 0.0f32;
        for (i, &c) in region.iter().enumerate() {
            if c > peak_val {
                peak_val = c;
                peak_idx = i;
            }
        }
        let lag = min_lag + peak_idx;
        let freq = self.sample_rate as f32 / (lag as f32);
        if freq <= 0.0 || peak_val < self.cfg.min_confidence { return Vec::new(); }

        // Convert frequency to MIDI note number.
        let midi = 69.0 + 12.0 * (freq / 440.0).log2();
        let midi_i = midi.round() as u8;
        if !(0..=127).contains(&midi_i) { return Vec::new(); }

        let note_name = Note::from_midi(midi_i);
        let onset = note_name != self.last_note;
        self.last_note = Some(note_name);
        self.last_midi = midi_i;
        self.last_confidence = peak_val;
        self.last_onset = onset;

        vec![NoteEvent {
            note: note_name,
            midi: midi_i,
            confidence: peak_val,
            velocity: peak_val.min(1.0),
            onset,
            off: false,
            t_capture: Instant::now(),
            t_detect: Instant::now(),
        }]
    }

    /// Emits a note‑off event for the last detected note.
    pub fn emit_off(&mut self) -> Option<NoteEvent> {
        let note = self.last_note.take()?;
        let midi = self.last_midi;
        let conf = self.last_confidence;
        let onset = self.last_onset;
        self.last_onset = false;
        Some(NoteEvent {
            note,
            midi,
            confidence: conf,
            velocity: conf,
            onset,
            off: true,
            t_capture: Instant::now(),
            t_detect: Instant::now(),
        })
    }
}

/// Low‑level audio capture using cpal. The callback only forwards samples to the
/// pitch detector; all heavy work (mapping, injection, logging) happens on
/// other threads.
pub struct AudioCapture {
    stream: Option<Stream>,
    pitch: PitchDetector,
    logger: Option<EventLogger>,
    stop: AtomicBool,
}

impl AudioCapture {
    pub fn new(settings: &AudioSettings, logger: Option<EventLogger>) -> Result<Self> {
        let pitch_cfg = PitchConfig::from_settings(settings);
        let pitch = PitchDetector::new(pitch_cfg, logger.as_ref());

        let host = cpal::default_host();
        let device = settings.device
            .as_ref()
            .map(|d| host.output_device_by_name(d))
            .unwrap_or_else(|| host.default_output_device())
            .context("no audio output device available")?;

        let supported = device.default_input_config()?;
        let mut config = supported.config();
        config.sample_rate = cpal::SampleRate(settings.sample_rate);
        config.channels = settings.channels as u16;
        config.sample_format = SampleFormat::F32;

        let err_fn = |err| eprintln!("cpal error: {err}");
        let (tx, rx) = crossbeam_channel::bounded(256);
        let pitch = Arc::new(cpal::cpal::PitchDetector::new(pitch_cfg, None)?);

        let stream = device.build_input_stream(
            &config,
            move |data, _| {
                // SAFETY: cpal guarantees data is a flat slice of f32.
                let samples = unsafe { std::slice::from_raw_parts(data.as_ptr() as *const f32, data.len() / 4) };
                let _ = tx.try_send(samples.to_vec());
            },
            err_fn,
            None,
        )?;

        Ok(Self { stream: Some(stream), pitch, logger, stop: AtomicBool::new(false) })
    }

    pub fn start(&self) -> Result<()> {
        if let Some(stream) = self.stream.as_ref() {
            stream.play()?;
        }
        Ok(())
    }

    pub fn stop(&self) -> Result<()> {
        if let Some(stream) = self.stream.as_ref() {
            stream.pause()?;
        }
        Ok(())
    }

    /// Consume any pending sample vectors from the channel and feed them to the
    /// pitch detector. Returns the most recent note event if one was produced.
    pub fn poll(&mut self) -> Option<NoteEvent> {
        // In a real implementation we would drain the channel; for this proof
        // we just call the detector on a dummy slice (the real driver feeds it).
        // We'll delegate to the pitch detector's internal state if needed.
        self.pitch.emit_off()
    }
}
