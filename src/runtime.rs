use crate::audio::{AudioCapture, NoteEvent};
use crate::config::{Profile, Settings};
use crate::input::InputInjector;
use crate::mapping::{ActionType, MappingEngine};
use crate::mascot::MascotBridge;
use crate::midi::{MidiPedals, PedalEvent};
use crate::music::Note;
use crate::telemetry::{EventLogger, LatencySummary, LatencyTracker};
use anyhow::Result;
use crossbeam_channel::{Receiver, Sender, bounded, select};
use serde::Serialize;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct MappingView {
    pub note: Note,
    pub key: String,
    pub label: String,
    pub action: ActionType,
}

#[derive(Debug, Clone, Default)]
pub struct UiSnapshot {
    pub profile_name: String,
    pub profile_description: String,
    pub note: Option<Note>,
    pub note_active: bool,
    pub frequency_hz: Option<f32>,
    pub cents: f32,
    pub confidence: f32,
    pub last_action: String,
    pub audio_status: String,
    pub midi_status: String,
    pub kick_active: bool,
    pub hihat_active: bool,
    pub input_status: String,
    pub mascot_status: String,
    pub latency: LatencySummary,
    pub mappings: Vec<MappingView>,
    pub recent_notes: VecDeque<String>,
}

#[derive(Debug, Clone)]
pub enum UiCommand {
    LoadProfile(PathBuf),
    PreviewNote(Note),
    Stop,
}

#[derive(Clone)]
pub struct HubHandle {
    snapshot: Arc<RwLock<UiSnapshot>>,
    commands: Sender<UiCommand>,
    stop: Arc<AtomicBool>,
}

impl HubHandle {
    pub fn snapshot(&self) -> UiSnapshot {
        self.snapshot
            .read()
            .map(|state| state.clone())
            .unwrap_or_default()
    }

    pub fn send(&self, command: UiCommand) {
        let _ = self.commands.try_send(command);
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        self.send(UiCommand::Stop);
    }
}

pub struct HubRuntime {
    mapper: MappingEngine,
    note_tx: Sender<NoteEvent>,
    note_rx: Receiver<NoteEvent>,
    pedal_rx: Receiver<PedalEvent>,
    commands: Receiver<UiCommand>,
    snapshot: Arc<RwLock<UiSnapshot>>,
    stop: Arc<AtomicBool>,
    audio: Option<AudioCapture>,
    _midi: Option<MidiPedals>,
    mascot: Option<MascotBridge>,
    logger: EventLogger,
}

impl HubRuntime {
    pub fn new(
        mut settings: Settings,
        profile: Profile,
        dry_run: bool,
    ) -> Result<(Self, HubHandle)> {
        if dry_run {
            settings.input.enabled = false;
        }
        let (note_tx, note_rx) = bounded(1024);
        let (pedal_tx, pedal_rx) = bounded(128);
        let (command_tx, command_rx) = bounded(64);
        let stop = Arc::new(AtomicBool::new(false));
        let logger = EventLogger::new(&settings.telemetry.log_path, settings.telemetry.enabled)?;
        let latency = LatencyTracker::new(settings.telemetry.latency_window);

        let input = InputInjector::start(&settings.input)?;
        let input_status = input.backend_status().to_owned();
        let mapper = MappingEngine::new(profile.clone(), Box::new(input), latency);

        let (audio, audio_status) =
            match AudioCapture::start(&settings.audio, &settings.pitch, note_tx.clone()) {
                Ok(audio) => {
                    let status = format!("listening: {}", audio.device_name());
                    (Some(audio), status)
                }
                Err(error) => {
                    log::warn!("audio capture unavailable: {error:#}");
                    (None, format!("unavailable: {error:#}"))
                }
            };

        let mut midi_status = if settings.midi.enabled {
            "no MIDI input found".to_owned()
        } else {
            "disabled".to_owned()
        };
        let midi = match MidiPedals::start(&settings.midi, pedal_tx) {
            Ok(Some(midi)) => {
                midi_status = format!("connected: {}", midi.port_name);
                Some(midi)
            }
            Ok(None) => None,
            Err(error) => {
                log::warn!("MIDI unavailable: {error:#}");
                midi_status = format!("unavailable: {error:#}");
                None
            }
        };

        let (mascot, mascot_status) = match MascotBridge::start(&settings.mascot) {
            Ok(bridge) => {
                let status = bridge.status().to_owned();
                (Some(bridge), status)
            }
            Err(error) => {
                log::warn!("mascot bridge unavailable: {error:#}");
                (None, format!("unavailable: {error:#}"))
            }
        };

        let snapshot = Arc::new(RwLock::new(snapshot_for(&profile)));
        {
            let mut state = snapshot.write().unwrap();
            state.audio_status = audio_status;
            state.midi_status = midi_status;
            state.input_status = input_status;
            state.mascot_status = mascot_status;
        }
        let handle = HubHandle {
            snapshot: Arc::clone(&snapshot),
            commands: command_tx,
            stop: Arc::clone(&stop),
        };
        Ok((
            Self {
                mapper,
                note_tx,
                note_rx,
                pedal_rx,
                commands: command_rx,
                snapshot,
                stop,
                audio,
                _midi: midi,
                mascot,
                logger,
            },
            handle,
        ))
    }

    pub fn run(mut self) {
        log::info!(
            "Bass-Loaded runtime started with profile {}",
            self.mapper.profile().name
        );
        while !self.stop.load(Ordering::Relaxed) {
            select! {
                recv(self.note_rx) -> event => {
                    match event {
                        Ok(event) => self.process_note(event),
                        Err(_) => break,
                    }
                }
                recv(self.pedal_rx) -> event => {
                    if let Ok(event) = event {
                        self.process_pedal(event);
                    }
                }
                recv(self.commands) -> command => {
                    match command {
                        Ok(UiCommand::LoadProfile(path)) => self.load_profile(path),
                        Ok(UiCommand::PreviewNote(note)) => self.preview_note(note),
                        Ok(UiCommand::Stop) | Err(_) => break,
                    }
                }
                default(Duration::from_millis(100)) => {}
            }
        }
        self.shutdown();
    }

    fn process_pedal(&mut self, event: PedalEvent) {
        self.mapper.handle_pedal(event.pedal, event.pressed);
        self.logger.log("midi_pedal", &event);

        let mut state = self.snapshot.write().unwrap();
        match event.pedal {
            "kick" => state.kick_active = event.pressed,
            "hihat" => state.hihat_active = event.pressed,
            _ => {}
        }
        state.last_action = format!(
            "{} {}",
            if event.pedal == "kick" {
                "Kick"
            } else {
                "Hi-hat"
            },
            if event.pressed { "pressed" } else { "released" }
        );
    }

    fn process_note(&mut self, event: NoteEvent) {
        self.mapper.handle_note_event(&event);
        if let Some(mascot) = &self.mascot {
            mascot.publish_note(&event);
        }
        self.logger.log("note", &NoteLog::from(&event));
        let action = self
            .mapper
            .profile()
            .notes
            .get(&event.note.to_string())
            .cloned();
        let mut state = self.snapshot.write().unwrap();
        state.note = Some(event.note);
        state.note_active = !event.off;
        if event.frequency_hz.is_some() {
            state.frequency_hz = event.frequency_hz;
        }
        state.cents = event.cents;
        state.confidence = event.confidence;
        if let Some(action) = action {
            state.last_action = if action.label.is_empty() {
                action.key.unwrap_or_else(|| format!("{:?}", action.kind))
            } else {
                action.label
            };
        } else {
            state.last_action = "unmapped".to_owned();
        }
        if event.onset {
            if state.recent_notes.len() == 12 {
                state.recent_notes.pop_back();
            }
            state.recent_notes.push_front(event.note.to_string());
        }
        state.latency = self.mapper.latency().summary();
    }

    fn load_profile(&mut self, path: PathBuf) {
        match Profile::load(&path) {
            Ok(profile) => {
                self.mapper.set_profile(profile.clone());
                let mut state = self.snapshot.write().unwrap();
                let previous_audio = state.audio_status.clone();
                let previous_midi = state.midi_status.clone();
                let previous_input = state.input_status.clone();
                let previous_mascot = state.mascot_status.clone();
                *state = snapshot_for(&profile);
                state.audio_status = previous_audio;
                state.midi_status = previous_midi;
                state.input_status = previous_input;
                state.mascot_status = previous_mascot;
                self.logger.log("profile_loaded", &profile.name);
                log::info!("loaded profile {}", profile.name);
            }
            Err(error) => {
                log::warn!("failed to load {}: {error:#}", path.display());
                self.snapshot.write().unwrap().last_action = format!("profile error: {error}");
            }
        }
    }

    fn preview_note(&mut self, note: Note) {
        let now = Instant::now();
        self.process_note(NoteEvent {
            note,
            confidence: 1.0,
            velocity: 1.0,
            frequency_hz: Some(note.frequency()),
            cents: 0.0,
            t_capture: now,
            t_detect: now,
            onset: true,
            off: false,
        });
        let sender = self.note_tx.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(220));
            let _ = sender.send(NoteEvent::off(note, Instant::now()));
        });
    }

    fn shutdown(&mut self) {
        log::info!("shutting down Bass-Loaded");
        self.mapper.release_all();
        if let Some(audio) = &mut self.audio {
            audio.stop();
        }
        if let Some(mascot) = &mut self.mascot {
            mascot.stop();
        }
        let summary = self.mapper.latency().summary();
        self.logger.log("latency_summary", &summary);
        println!(
            "Latency summary: {}",
            serde_json::to_string(&summary).unwrap_or_default()
        );
        log::info!("Bass-Loaded stopped");
    }
}

#[derive(Serialize)]
struct NoteLog {
    note: String,
    confidence: f32,
    frequency_hz: Option<f32>,
    onset: bool,
    off: bool,
}

impl From<&NoteEvent> for NoteLog {
    fn from(event: &NoteEvent) -> Self {
        Self {
            note: event.note.to_string(),
            confidence: event.confidence,
            frequency_hz: event.frequency_hz,
            onset: event.onset,
            off: event.off,
        }
    }
}

impl Serialize for PedalEvent {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("PedalEvent", 4)?;
        state.serialize_field("pedal", self.pedal)?;
        state.serialize_field("pressed", &self.pressed)?;
        state.serialize_field("note", &self.note)?;
        state.serialize_field("velocity", &self.velocity)?;
        state.end()
    }
}

fn snapshot_for(profile: &Profile) -> UiSnapshot {
    let mut mappings: Vec<MappingView> = profile
        .notes
        .iter()
        .filter_map(|(name, action)| {
            Some(MappingView {
                note: name.parse().ok()?,
                key: action
                    .key
                    .clone()
                    .or_else(|| action.direction.clone())
                    .unwrap_or_default(),
                label: action.label.clone(),
                action: action.kind,
            })
        })
        .collect();
    mappings.sort_by_key(|mapping| mapping.note);
    UiSnapshot {
        profile_name: profile.name.clone(),
        profile_description: profile.description.clone(),
        audio_status: "starting audio…".to_owned(),
        midi_status: if profile.pedals.is_empty() {
            "no pedal mappings".to_owned()
        } else {
            "starting MIDI…".to_owned()
        },
        mascot_status: "starting…".to_owned(),
        mappings,
        ..UiSnapshot::default()
    }
}
