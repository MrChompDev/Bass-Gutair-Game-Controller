# Bass-Loaded — Rust edition

Bass-Loaded turns a monophonic bass guitar into a keyboard/mouse controller. The native Rust application detects pitch, maps notes through per-game JSON profiles, reads MIDI pedals, publishes mascot events over WebSocket, and displays every note on a four-string, 24-fret bass board.

The original Python implementation is preserved in `legacy/python/`; **Cargo is now the supported build and runtime path**.

## Application features

- Live note name, frequency, cents deviation, confidence, and mapped action.
- Standard bass tuning: **E1, A1, D2, G2**, frets **0–24**.
- Every board cell shows its note name and string/fret location.
- The detected note is highlighted, and all playable positions are listed.
- Click any fret to preview its mapped input without a guitar.
- Active profile mapping table and chromatic E1–G4 note directory.
- Runtime switching between shipped JSON profiles.
- Sustain-to-hold, onset-to-tap, short-pluck-tap/long-sustain-hold, and pedal mouse turning.
- JSONL event logging and average/p95/min/max pluck-to-input latency summaries.
- Safe dry-run mode when no input device or supported desktop injection backend is available.

## Prerequisites

- Rust **1.88 or newer** (`rustup update stable`).
- Linux development packages for ALSA, udev, X11/XTest, and Wayland.

For Fedora:

```bash
sudo dnf install alsa-lib-devel libudev-devel libX11-devel libXtst-devel wayland-devel
```

For Ubuntu/Debian:

```bash
sudo apt install build-essential pkg-config libasound2-dev libudev-dev libx11-dev libxtst-dev libwayland-dev
```

The GUI and audio stack compile against these system libraries. No Python environment or PortAudio installation is needed.

## Build and validate

```bash
cargo build --release
cargo test
cargo clippy --all-targets -- -D warnings

# Validate the selected settings/profile without opening devices.
cargo run --release -- --validate

# Enumerate audio and MIDI input devices.
cargo run --release -- --list-devices
cargo run --release -- --list-midi-devices
```

## Run

```bash
# Native GUI
cargo run --release

# GUI with OS input injection disabled; fret clicks still exercise the mapper.
cargo run --release -- --dry-run

# Headless controller hub
cargo run --release -- --no-ui

# Explicit settings and profile
cargo run --release -- \
  --settings config/settings.json \
  --profile config/profiles/deadlock_kelvin.json

# Minecraft
cargo run --release -- --profile config/profiles/minecraft.json
```

The release executable is `target/release/bass-loaded`.

## First-use checklist

1. Copy `config/settings.example.json` to `config/settings.json` if needed.
2. Run `--list-devices` and set `audio.device` to part of the desired input name, or leave it `null` for the system default.
3. Keep `input.enabled` and `mascot.enabled` false for a display-only session, or pass `--dry-run` to disable only OS input.
4. Start the GUI and click several fret cells. The live note, action, mapping table, and string/fret positions should update.
5. Connect the bass and MIDI pedals, then verify the status fields before playing.
6. Use only bot/casual/sandbox contexts. Do not use synthetic input in ranked play.

### Yamaha DTX pedals

The shipped settings select the port containing `DTX` instead of the virtual `Midi Through` port. With no explicit port filter, automatic selection prefers a DTX and then other physical devices over virtual ports. Run `cargo run --release -- --list-midi-devices` to confirm the port name.

The DTX kick uses note **36**, and the hi-hat foot switch uses note **44**. Note-on, note-off, and zero-velocity note-off messages are accepted on every MIDI channel, including the DTX's channel 10. Continuous hi-hat position data on **CC4** is intentionally ignored. The GUI shows independent pressed/released indicators for both pedals; releasing one pedal does not cancel turning from the other.

### Wayland input note

The application uses Enigo with X11 and Wayland support. Wayland injection depends on the compositor exposing compatible virtual keyboard/pointer protocols; some desktops, including many GNOME configurations, do not permit this. In that case the app reports the input backend as unavailable while note detection and the fretboard continue working. Use `--dry-run` intentionally, or run a supported X11/wlroots session. The application never requests elevated privileges or bypasses desktop security.

## Profiles

Profiles remain compatible with the original JSON schema:

```json
{
  "name": "example",
  "notes": {
    "E1": { "action": "key_hold", "key": "w", "label": "Forward" },
    "A1": { "action": "key_tap_or_hold", "key": "1", "hold_threshold_ms": 150 }
  },
  "pedals": {
    "kick": { "action": "mouse_turn", "direction": "left" },
    "hihat": { "action": "mouse_turn", "direction": "right" }
  }
}
```

Supported actions are `key_hold`, `key_tap`, `key_tap_or_hold`, and `mouse_turn`. Every shipped profile is parsed and validated by the integration tests. `marvel_rivals.json` and `the_finals.json` are intentionally empty starter profiles until their bindings are configured.

## Tests

The suite covers:

- MIDI/frequency/note-name conversion and all string/fret positions.
- Synthetic E1 pitch detection and silence rejection.
- Hold, tap, tap-or-hold, monophonic release, and pedal behavior.
- MIDI note-on/note-off decoding.
- Latency window calculations and the G0 average threshold.
- Settings and all shipped game profiles.

Hardware-dependent behavior still requires an on-device microphone/instrument check; synthetic tests do not claim to validate a specific microphone, MIDI device, game, or compositor.

## Project layout

```text
src/
  main.rs       Native egui application and CLI
  audio.rs      CPAL input and streaming YIN pitch detection
  music.rs      Note model and four-string fretboard calculations
  config.rs     Settings/profile schemas and validation
  mapping.rs    Note/pedal action state machine
  input.rs      Queue-based Enigo keyboard/mouse worker
  midi.rs       MIDI pedal reader
  mascot.rs     WebSocket event bridge
  telemetry.rs  JSONL logging and latency summaries
  runtime.rs    Hub orchestration and live GUI snapshots
tests/          Rust integration tests
config/         Shared settings and per-game profiles
legacy/python/  Original implementation, retained for reference
```

See `docs/architecture.md` for the runtime and threading model.
