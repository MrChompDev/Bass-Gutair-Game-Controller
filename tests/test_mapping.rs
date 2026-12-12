use bass_loaded::audio::NoteEvent;
use bass_loaded::config::Profile;
use bass_loaded::mapping::{Action, ActionType, InputSink, MappingEngine};
use bass_loaded::music::Note;
use bass_loaded::telemetry::LatencyTracker;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
struct RecordingInput(Arc<Mutex<Vec<String>>>);

impl RecordingInput {
    fn events(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }
    fn push(&self, event: String) {
        self.0.lock().unwrap().push(event);
    }
}

impl InputSink for RecordingInput {
    fn key_down(&self, key: &str) {
        self.push(format!("down:{key}"));
    }
    fn key_up(&self, key: &str) {
        self.push(format!("up:{key}"));
    }
    fn key_tap(&self, key: &str) {
        self.push(format!("tap:{key}"));
    }
    fn set_turn(&self, direction: &str, active: bool) {
        self.push(format!("turn:{direction}:{active}"));
    }
}

fn action(kind: ActionType, key: &str) -> Action {
    Action {
        kind,
        key: Some(key.to_owned()),
        direction: None,
        hold_threshold_ms: 150,
        label: String::new(),
    }
}

fn profile() -> Profile {
    Profile {
        name: "test".into(),
        description: String::new(),
        game: String::new(),
        notes: BTreeMap::from([
            ("E1".into(), action(ActionType::KeyHold, "w")),
            ("A1".into(), action(ActionType::KeyTap, "1")),
            ("B1".into(), action(ActionType::KeyTapOrHold, "3")),
        ]),
        pedals: BTreeMap::from([
            (
                "kick".into(),
                Action {
                    kind: ActionType::MouseTurn,
                    key: None,
                    direction: Some("left".into()),
                    hold_threshold_ms: 150,
                    label: String::new(),
                },
            ),
            (
                "hihat".into(),
                Action {
                    kind: ActionType::MouseTurn,
                    key: None,
                    direction: Some("right".into()),
                    hold_threshold_ms: 150,
                    label: String::new(),
                },
            ),
        ]),
        knob: BTreeMap::new(),
        extra: BTreeMap::new(),
    }
}

fn event(name: &str, onset: bool, off: bool, time: Instant) -> NoteEvent {
    let note = name.parse::<Note>().unwrap();
    NoteEvent {
        note,
        confidence: if off { 0.0 } else { 0.95 },
        velocity: 0.95,
        frequency_hz: (!off).then(|| note.frequency()),
        cents: 0.0,
        t_capture: time,
        t_detect: time,
        onset,
        off,
    }
}

fn engine() -> (MappingEngine, RecordingInput) {
    let input = RecordingInput::default();
    let engine = MappingEngine::new(profile(), Box::new(input.clone()), LatencyTracker::new(20));
    (engine, input)
}

#[test]
fn hold_note_generates_down_and_up() {
    let (mut engine, input) = engine();
    let now = Instant::now();
    engine.handle_note_event_at(&event("E1", true, false, now), now);
    engine.handle_note_event_at(&event("E1", false, true, now), now);
    assert_eq!(input.events(), ["down:w", "up:w"]);
}

#[test]
fn tap_fires_only_on_onset() {
    let (mut engine, input) = engine();
    let now = Instant::now();
    engine.handle_note_event_at(&event("A1", true, false, now), now);
    engine.handle_note_event_at(&event("A1", false, false, now), now);
    engine.handle_note_event_at(&event("A1", false, true, now), now);
    assert_eq!(input.events(), ["tap:1"]);
}

#[test]
fn short_pluck_taps_on_release() {
    let (mut engine, input) = engine();
    let now = Instant::now();
    engine.handle_note_event_at(&event("B1", true, false, now), now);
    engine.handle_note_event_at(
        &event("B1", false, true, now + Duration::from_millis(50)),
        now + Duration::from_millis(50),
    );
    assert_eq!(input.events(), ["tap:3"]);
}

#[test]
fn sustained_note_crosses_hold_threshold() {
    let (mut engine, input) = engine();
    let now = Instant::now();
    engine.handle_note_event_at(&event("B1", true, false, now), now);
    let sustained = now + Duration::from_millis(160);
    engine.handle_note_event_at(&event("B1", false, false, sustained), sustained);
    engine.handle_note_event_at(&event("B1", false, true, sustained), sustained);
    assert_eq!(input.events(), ["down:3", "up:3"]);
}

#[test]
fn a_new_onset_releases_other_holds_without_a_tap() {
    let (mut engine, input) = engine();
    let now = Instant::now();
    engine.handle_note_event_at(&event("E1", true, false, now), now);
    engine.handle_note_event_at(&event("B1", true, false, now), now);
    engine.handle_note_event_at(&event("A1", true, false, now), now);
    assert_eq!(input.events(), ["down:w", "up:w", "tap:1"]);
}

#[test]
fn pedal_turn_starts_and_stops() {
    let (engine, input) = engine();
    engine.handle_pedal("kick", true);
    engine.handle_pedal("kick", false);
    assert_eq!(input.events(), ["turn:left:true", "turn:left:false"]);
}

#[test]
fn both_dtx_pedals_emit_independent_turn_events() {
    let (engine, input) = engine();
    engine.handle_pedal("kick", true);
    engine.handle_pedal("hihat", true);
    engine.handle_pedal("kick", false);
    engine.handle_pedal("hihat", false);
    assert_eq!(
        input.events(),
        [
            "turn:left:true",
            "turn:right:true",
            "turn:left:false",
            "turn:right:false"
        ]
    );
}
