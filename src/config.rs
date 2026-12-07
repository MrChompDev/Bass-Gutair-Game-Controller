use crate::mapping::Action;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub audio: AudioSettings,
    pub pitch: PitchSettings,
    pub midi: MidiSettings,
    pub input: InputSettings,
    pub mascot: MascotSettings,
    pub telemetry: TelemetrySettings,
    pub profile: PathBuf,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            audio: AudioSettings::default(),
            pitch: PitchSettings::default(),
            midi: MidiSettings::default(),
            input: InputSettings::default(),
            mascot: MascotSettings::default(),
            telemetry: TelemetrySettings::default(),
            profile: PathBuf::from("config/profiles/default.json"),
        }
    }
}

impl Settings {
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let text = fs::read_to_string(path).with_context(|| {
            format!(
                "could not read settings '{}'; copy config/settings.example.json and edit it",
                path.display()
            )
        })?;
        let settings: Self = serde_json::from_str(&text)
            .with_context(|| format!("invalid settings JSON in '{}'", path.display()))?;
        settings.validate()?;
        Ok(settings)
    }

    pub fn validate(&self) -> Result<()> {
        if self.audio.sample_rate < 8_000 {
            bail!("audio.sample_rate must be at least 8000 Hz");
        }
        if self.audio.channels == 0 {
            bail!("audio.channels must be greater than zero");
        }
        if self.audio.hop_size < 64 {
            bail!("audio.hop_size must be at least 64 samples");
        }
        if !(0.0..=1.0).contains(&self.pitch.min_confidence) {
            bail!("pitch.min_confidence must be between 0 and 1");
        }
        if self.input.turn_tick_ms == 0 {
            bail!("input.turn_tick_ms must be greater than zero");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    pub device: Option<String>,
    pub sample_rate: u32,
    pub blocksize: u32,
    pub hop_size: usize,
    pub channels: u16,
    pub high_pass_hz: f32,
    pub latency: String,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            device: None,
            sample_rate: 48_000,
            blocksize: 512,
            hop_size: 256,
            channels: 1,
            high_pass_hz: 35.0,
            latency: "low".to_owned(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PitchSettings {
    pub method: String,
    pub tolerance_cents: u16,
    pub min_confidence: f32,
    pub silence_db: f32,
    pub hold_ms: u64,
    pub retrigger_cooldown_ms: u64,
}

impl Default for PitchSettings {
    fn default() -> Self {
        Self {
            method: "yin".to_owned(),
            tolerance_cents: 50,
            min_confidence: 0.8,
            silence_db: -45.0,
            hold_ms: 100,
            retrigger_cooldown_ms: 35,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MidiSettings {
    pub enabled: bool,
    pub port_name_contains: Option<String>,
    pub kick_note: u8,
    pub hihat_note: u8,
}

impl Default for MidiSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            port_name_contains: None,
            kick_note: 36,
            hihat_note: 44,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct InputSettings {
    pub enabled: bool,
    pub backend: String,
    pub turn_mouse_dx_per_tick: i32,
    pub turn_tick_ms: u64,
}

impl Default for InputSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            backend: "auto".to_owned(),
            turn_mouse_dx_per_tick: 12,
            turn_tick_ms: 8,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct MascotSettings {
    pub enabled: bool,
    pub ws_host: String,
    pub ws_port: u16,
    pub idle_blink_ms: u64,
}

impl Default for MascotSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            ws_host: "127.0.0.1".to_owned(),
            ws_port: 8765,
            idle_blink_ms: 3500,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TelemetrySettings {
    pub enabled: bool,
    pub log_path: PathBuf,
    pub latency_window: usize,
}

impl Default for TelemetrySettings {
    fn default() -> Self {
        Self {
            enabled: true,
            log_path: PathBuf::from("logs/hub.jsonl"),
            latency_window: 200,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub game: String,
    #[serde(default)]
    pub notes: BTreeMap<String, Action>,
    #[serde(default)]
    pub pedals: BTreeMap<String, Action>,
    #[serde(default)]
    pub knob: BTreeMap<String, Action>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl Profile {
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let text = fs::read_to_string(path)
            .with_context(|| format!("could not read profile '{}'", path.display()))?;
        let mut profile: Self = serde_json::from_str(&text)
            .with_context(|| format!("invalid profile JSON in '{}'", path.display()))?;
        if profile.name.is_empty() {
            profile.name = path
                .file_stem()
                .and_then(|name| name.to_str())
                .unwrap_or("unnamed")
                .to_owned();
        }
        profile.validate()?;
        Ok(profile)
    }

    pub fn validate(&self) -> Result<()> {
        for (name, action) in &self.notes {
            name.parse::<crate::music::Note>()
                .with_context(|| format!("profile contains invalid note '{name}'"))?;
            action.validate().with_context(|| format!("note {name}"))?;
        }
        for action in self.pedals.values().chain(self.knob.values()) {
            action.validate()?;
        }
        Ok(())
    }
}
