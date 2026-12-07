# Rust architecture

## Event flow

```text
CPAL input callback
  | bounded sample queue (try_send; real-time callback never blocks)
  v
Pitch worker: high-pass -> YIN -> two-block note stabilization
  | NoteEvent queue
  v
Hub runtime -----> MappingEngine -----> bounded input queue -----> Enigo worker
  |                    |                    key/mouse/turn commands
  |                    +--> LatencyTracker
  |
  +--> live UiSnapshot (GUI polls a clone)
  +--> MascotBridge (local Tokio WebSocket broadcast)
  +--> JSONL EventLogger

midir callback --> PedalEvent queue --> Hub runtime --> MappingEngine
```

The GUI never runs in the audio callback. Audio capture, pitch detection, mapping, input injection, MIDI, mascot networking, and rendering have separate ownership boundaries.

## Pitch and note model

The detector uses a rolling YIN difference function and cumulative mean normalized difference. A parabolic period estimate is converted to the nearest MIDI note with cents deviation. Candidates must survive two consecutive analysis hops before an onset is emitted. Missed detections must exceed `pitch.hold_ms` before note-off, which prevents stuck keys and short false releases.

The note model uses MIDI 0–127 and equal temperament (`A4 = 440 Hz`). Standard tuning is E1 (28), A1 (33), D2 (38), and G2 (43). A position is valid when `0 <= note_midi - open_string_midi <= 24`; all matching positions are returned, not just the lowest fret.

## Mapping semantics

- `key_hold`: key down when active, key up on note-off or replacement.
- `key_tap`: one tap on onset.
- `key_tap_or_hold`: tap on release before the threshold; sustained events past the threshold produce key down, then key up on release.
- `mouse_turn`: relative X ticks while the mapped pedal is held.

A new onset releases other active holds. Replacing a pending tap-or-hold does **not** accidentally emit its tap. The injector tracks pressed inputs and releases them during shutdown.

## Failure behavior

Hardware initialization is isolated. Missing audio/MIDI devices or an unavailable desktop input protocol produces a status message instead of preventing the note board from opening. `--dry-run` explicitly disables OS injection. The input queue is bounded so a stalled backend cannot grow memory indefinitely.

## Shutdown

Closing the GUI signals the runtime, joins its thread, releases held inputs, stops audio and MIDI, closes the mascot listener, writes the latency summary, and flushes telemetry. Headless mode handles Ctrl+C through the same shutdown path.

## Validation boundary

Unit/integration tests verify deterministic DSP and mapping behavior. Actual microphone latency, pedal device names, compositor input support, and game compatibility must be checked on the target machine. The G0 latency budget remains an on-device measurement requirement, not a claim derived from synthetic tests.
