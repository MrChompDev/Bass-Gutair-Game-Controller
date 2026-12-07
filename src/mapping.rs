use crate::audio::NoteEvent;
use crate::config::Profile;
use crate::music::Note;
use crate::telemetry::LatencyTracker;
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActionType {
    KeyHold,
    KeyTap,
    KeyTapOrHold,
    MouseTurn,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Action {
    #[serde(rename = "action")]
    pub kind: ActionType,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub direction: Option<String>,
    #[serde(default = "default_hold_threshold")]
    pub hold_threshold_ms: u64,
    #[serde(default, alias = "tap_label")]
    pub label: String,
}

const fn default_hold_threshold() -> u64 {
    150
}

impl Action {
    pub fn validate(&self) -> Result<()> {
        match self.kind {
            ActionType::MouseTurn => {
                if !matches!(self.direction.as_deref(), Some("left" | "right")) {
                    bail!("mouse_turn requires direction 'left' or 'right'");
                }
            }
            _ => {
                if self.key.as_deref().is_none_or(str::is_empty) {
                    bail!("{:?} requires a key", self.kind);
                }
            }
        }
        Ok(())
    }
}

pub trait InputSink: Send {
    fn key_down(&self, key: &str);
    fn key_up(&self, key: &str);
    fn key_tap(&self, key: &str);
    fn set_turn(&self, direction: &str, active: bool);
    fn release_all(&self) {}
}

#[derive(Debug, Default)]
pub struct NoopInput;

impl InputSink for NoopInput {
    fn key_down(&self, key: &str) {
        log::debug!("dry-run key down: {key}");
    }
    fn key_up(&self, key: &str) {
        log::debug!("dry-run key up: {key}");
    }
    fn key_tap(&self, key: &str) {
        log::debug!("dry-run key tap: {key}");
    }
    fn set_turn(&self, direction: &str, active: bool) {
        log::debug!("dry-run turn {direction}: {active}");
    }
}

#[derive(Debug)]
struct ActiveNote {
    key: String,
    started: Instant,
    hold_emitted: bool,
}

pub struct MappingEngine {
    profile: Profile,
    input: Box<dyn InputSink>,
    latency: LatencyTracker,
    active: HashMap<Note, ActiveNote>,
}

impl MappingEngine {
    pub fn new(profile: Profile, input: Box<dyn InputSink>, latency: LatencyTracker) -> Self {
        Self {
            profile,
            input,
            latency,
            active: HashMap::new(),
        }
    }

    pub fn profile(&self) -> &Profile {
        &self.profile
    }

    pub fn set_profile(&mut self, profile: Profile) {
        self.release_all();
        self.profile = profile;
    }

    pub fn latency(&self) -> &LatencyTracker {
        &self.latency
    }

    pub fn handle_note_event(&mut self, event: &NoteEvent) {
        self.handle_note_event_at(event, Instant::now());
    }

    pub fn handle_note_event_at(&mut self, event: &NoteEvent, now: Instant) {
        if event.off {
            self.handle_off(event, now);
            return;
        }

        let Some(action) = self.profile.notes.get(&event.note.to_string()).cloned() else {
            if event.onset {
                self.release_other_notes(None, now);
            }
            return;
        };
        let Some(key) = action.key.clone() else {
            return;
        };

        if event.onset {
            self.release_other_notes(Some(event.note), now);
        }

        match action.kind {
            ActionType::KeyHold => {
                if !self.active.contains_key(&event.note) {
                    self.input.key_down(&key);
                    self.active.insert(
                        event.note,
                        ActiveNote {
                            key,
                            started: now,
                            hold_emitted: true,
                        },
                    );
                    self.latency
                        .record(event.t_capture, now, event.note, "hold_down");
                }
            }
            ActionType::KeyTap => {
                if event.onset {
                    self.input.key_tap(&key);
                    self.latency.record(event.t_capture, now, event.note, "tap");
                }
            }
            ActionType::KeyTapOrHold => {
                if event.onset && !self.active.contains_key(&event.note) {
                    self.active.insert(
                        event.note,
                        ActiveNote {
                            key,
                            started: now,
                            hold_emitted: false,
                        },
                    );
                } else if let Some(active) = self.active.get_mut(&event.note) {
                    let elapsed = now.duration_since(active.started).as_millis() as u64;
                    if !active.hold_emitted && elapsed >= action.hold_threshold_ms {
                        self.input.key_down(&active.key);
                        active.hold_emitted = true;
                        self.latency
                            .record(event.t_capture, now, event.note, "hold_threshold");
                    }
                }
            }
            ActionType::MouseTurn => {}
        }
    }

    fn handle_off(&mut self, event: &NoteEvent, now: Instant) {
        let Some(active) = self.active.remove(&event.note) else {
            return;
        };
        let Some(action) = self.profile.notes.get(&event.note.to_string()) else {
            self.input.key_up(&active.key);
            return;
        };
        match action.kind {
            ActionType::KeyHold => self.input.key_up(&active.key),
            ActionType::KeyTapOrHold if active.hold_emitted => self.input.key_up(&active.key),
            ActionType::KeyTapOrHold => {
                self.input.key_tap(&active.key);
                self.latency
                    .record(event.t_capture, now, event.note, "tap_release");
            }
            _ => {}
        }
    }

    fn release_other_notes(&mut self, except: Option<Note>, _now: Instant) {
        let notes: Vec<Note> = self
            .active
            .keys()
            .copied()
            .filter(|note| Some(*note) != except)
            .collect();
        for note in notes {
            if let Some(active) = self.active.remove(&note) {
                let should_key_up =
                    self.profile
                        .notes
                        .get(&note.to_string())
                        .is_some_and(|action| {
                            action.kind == ActionType::KeyHold || active.hold_emitted
                        });
                if should_key_up {
                    self.input.key_up(&active.key);
                }
            }
        }
    }

    pub fn handle_pedal(&self, pedal: &str, pressed: bool) {
        let Some(action) = self.profile.pedals.get(pedal) else {
            return;
        };
        match action.kind {
            ActionType::MouseTurn => {
                if let Some(direction) = &action.direction {
                    self.input.set_turn(direction, pressed);
                }
            }
            ActionType::KeyHold | ActionType::KeyTapOrHold => {
                if pressed && let Some(key) = &action.key {
                    self.input.key_down(key);
                } else if !pressed && let Some(key) = &action.key {
                    self.input.key_up(key);
                }
            }
            ActionType::KeyTap => {
                if pressed && let Some(key) = &action.key {
                    self.input.key_tap(key);
                }
            }
        }
    }

    pub fn release_all(&mut self) {
        self.release_other_notes(None, Instant::now());
        self.input.release_all();
    }
}
