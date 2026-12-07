# Architecture

## Overview

Bass-Loaded is a local input hub. It converts bass-guitar pitch into standard keyboard/mouse events, reads e-kit pedals over MIDI for turning, and publishes the same hub events to a mascot WebSocket bridge.

**Design principle:** all inputs feed one hub; the hub emits standard input events; games and mascot never know the controller exists.

```text
                         +-------------------+
USB bass mic ----------> | AudioCapture      |
                         | sounddevice cb    |
                         +---------+---------+
                                   | float32 block
                                   v
                         +-------------------+
                         | PitchDetector     |
                         | aubio YIN         |
                         +---------+---------+
                                   | NoteEvent queue
                                   v
MIDI pedals -----------> +-------------------+      +--------------------+
python-rtmidi            | MappingEngine     | ---> | InputInjector      |
                         | profile + state   |      | key/mouse queue    |
                         +---------+---------+      +---------+----------+
                                   |                          |
                                   | HubEvent                 | python-xlib
                                   v                          v
                         +-------------------+      +--------------------+
                         | MascotBridge      |      | Game / OS          |
                         | WebSocket publish |      | sees normal input  |
                         +-------------------+      +--------------------+
```

---

## Hot-path design

The audio-to-key path is latency-critical. G0 target: **<=100 ms average, 75 ms stretch**.

### Rules

1. **Audio thread never touches UI.** The sounddevice callback only hands samples to pitch detection and pushes events to a queue.
2. **No per-frame allocation in hot loop.** Reuse buffers; avoid object creation in the callback where possible.
3. **Key injection runs on its own thread.** Mapping consumes note events; injector consumes input commands via a queue.
4. **Latency is config, not code.** Tune `blocksize` (256-512 samples @ 48 kHz ≈ 5.3-10.7 ms), aubio hop, and confidence/silence thresholds.
5. **Measure on day one.** Log pluck-to-key time. Do not guess.

### Latency budget (initial)

| Stage | Budget target | Notes |
|---|---:|---|
| Audio block | ~5-11 ms | 256-512 samples @ 48 kHz |
| Pitch detection | ~1-5 ms | aubio YIN, hop-sized chunks |
| Queue + mapping | <2 ms | In-process queue handoff |
| Injector + X11 | <5 ms | xlib fake_input + sync |
| **Total avg** | **<=100 ms** | **75 ms stretch goal** |

Use `scripts/latency_bench.py` and `telemetry/latency.py` to report avg/p95/max and G0 pass/fail.

---

## Module responsibilities

| Module | Responsibility | Must not do |
|---|---|---|
| `audio/capture.py` | Open/close PortAudio stream, invoke callback | Log/UI/allocations in callback hot path |
| `audio/pitch.py` | Monophonic note detection, emit `NoteEvent` | Block on queue; touch UI |
| `midi/pedals.py` | Read MIDI note on/off for pedals | Inject keys directly; own mapping logic |
| `mapping/models.py` | Dataclasses/enums for profiles/actions | Runtime I/O |
| `mapping/profiles.py` | Load/validate JSON profiles | Hardcode game behavior outside schema |
| `mapping/engine.py` | Note/pedal events -> action intents; hold/tap state | Direct OS input calls except via injector interface |
| `input/injector.py` | Consumer thread; dispatch commands to keyboard/mouse | Run on audio thread |
| `input/keyboard.py` | X11 key down/up/tap; track pressed keys | Leave stuck keys on shutdown |
| `input/mouse.py` | Synthetic mouse-X turning while pedal held | Spin without sleep/tick control |
| `mascot/bridge.py` | WebSocket server/broadcast to mascot host | Couple to a specific mascot app protocol beyond documented events |
| `mascot/events.py` | Hub event envelope | Game-specific logic |
| `telemetry/latency.py` | Pluck-to-key samples, summary, G0 check | Block hot path |
| `telemetry/logger.py` | JSONL logging off hot path | Synchronous heavy logging in callback |
| `ui/*` | Profile editing, HUD, status | Audio callback work |

---

## Event model

### NoteEvent (internal)

```text
NoteEvent {
  note: "F#1",
  midi: 30,
  confidence: 0.92,
  velocity: 0.92,
  t_capture: perf_counter,
  t_detect: perf_counter,
  onset: bool,
  off: bool
}
```

### Hub -> Mascot WebSocket message (external)

```json
{
  "type": "mascot",
  "state": "excited",
  "source": "note_on",
  "note": "A1",
  "t": 123456.789
}
```

State values are intentionally simple: `neutral`, `talking`, `excited`, `blink`, with optional extensions (`sad`, `hype`) as needed.

---

## Profile schema

Profiles live in `config/profiles/*.json`.

```json
{
  "name": "deadlock_kelvin",
  "description": "...",
  "game": "Deadlock",
  "notes": {
    "E1": { "action": "key_hold", "key": "w", "label": "Walk forward" },
    "G#1": { "action": "key_hold", "key": "mouse_left", "label": "Fire" },
    "A1": { "action": "key_tap_or_hold", "key": "1", "hold_threshold_ms": 150 }
  },
  "pedals": {
    "kick": { "action": "mouse_turn", "direction": "left" },
    "hihat": { "action": "mouse_turn", "direction": "right" }
  },
  "knob": {
    "off": { "action": "key_tap", "key": "Escape" }
  }
}
```

### Supported action types (v1)

| Action | Behavior |
|---|---|
| `key_hold` | Key down on note onset/active, key up on note off |
| `key_tap` | Tap on onset |
| `key_tap_or_hold` | Short pluck taps on release; sustain past threshold emits hold |
| `mouse_turn` | While pedal active, emit relative mouse-X ticks |

---

## Threading model

| Thread | Owner | Notes |
|---|---|---|
| Audio callback thread | PortAudio/sounddevice | Real-time-ish; minimal work only |
| Main/control thread | app/UI | Loads config, handles shutdown |
| Input injector thread | `InputInjector` | Consumes key/mouse command queue |
| Mouse turn thread | `MouseTurner` | Emits relative movement while pedal active |
| MIDI callback context | rtmidi | Keep callback lightweight; forward to mapper |
| Mascot WebSocket loop thread | asyncio/websockets | Broadcast only |

**Shutdown rule:** on exit/signal, release all pressed keys, stop turning, close MIDI/audio/WS, flush logs.

---

## Safety & integrity constraints

These are product constraints, not suggestions:

- **No ranked/competitive play** in any game while using synthetic input.
- **Public build only** for Deadlock; no private/exclusive test build content.
- **Casual/bot/sandbox only** as specified per episode gate.
- **Zero stuck keys**. Any stuck-key incident blocks gate progression.
- **Zero anti-cheat events**. Any event = full stop and reassess.
- **Crash discipline**. 3 clean bot matches before live-match-adjacent filming where applicable.

---

## Known risks / technical debt to track

- **Wayland input injection:** X11 backend via `python-xlib` is MVP; add backend abstraction early.
- **Mouse-left as key:** some games distinguish mouse button injection from keyboard; normalize in injector.
- **Pitch stability:** slides/harmonics/false triggers need high-pass, tolerance zones, debounce, and calibration UI.
- **Per-frame allocations:** Python object creation in hot path must be profiled and reduced during G0.
- **Mascot host protocol:** PTube/Flood Tuber specifics may require an adapter layer; keep bridge generic.
- **Game-state hooks:** "player eliminated / kill / win" triggers may start manual before any game integration. No memory reading or invasive hooks. Manual/hotkey triggers are acceptable v1.