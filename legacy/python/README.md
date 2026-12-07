# Bass-Loaded (Working Title)

A bass guitar as a game controller. **Bass-Loaded** is a custom software hub that turns monophonic bass notes into keyboard/mouse events, reads e-kit pedals over MIDI for turning, and drives a pixel-shark mascot through the same event pipeline used for gameplay.

> Status: **Pre-production / scaffold** (PRD Rev 5, 29 Nov 2026).  
> This repo currently contains the file structure and design docs; implementation code is intentionally staged before being written to source files.

---

## What this project is

- **The product:** a working, re-mappable bass→keyboard input hub.
- **The content:** a 6-video YouTube series documenting build, calibration, and 5 gameplay episodes.
- **The hook:** the bass that plays the game also plays the mascot.

### Target games (series plan)

| Episode | Game | Role | Linux status | Safety note |
|---|---|---|---|---|
| 1 | — | Build / hub demo | — | — |
| 2 | Deadlock (Kelvin) | Calibration + first light | Proton (verify before shoot) | Bot Match + Sandbox only |
| 3 | Team Fortress 2 | Public debut | Native Linux | Casual servers only |
| 4 | Counter-Strike 2 | Headline act | Native Linux | Casual/community only, never ranked |
| 5 | Marvel Rivals | Hero shooter | Proton (48h pre-shoot check) | Swap-ready with Ep. 6 |
| 6 | The Finals | Closer | Proton (48h pre-shoot check) | Swap-ready with Ep. 5 |

**Hard rule:** no ranked/competitive matchmaking in any game. No private Deadlock test build content. No anti-cheat risk-taking.

---

## Core concept

The bass produces one dominant pitch at a time, which maps cleanly to game input:

- **Sustain = hold key**
- **Pluck = tap key**
- **Pitch = action** (mapped by note, not string+fret)

All inputs feed one hub. The hub emits standard input events. Games and mascot never know the controller exists.

```text
USB mic callback -> aubio (note) -> event queue -> mapping engine -> key/mouse injector -> game
   [C lib]             [C lib]          [thread boundary]              [X11 syscall]

Same hub events -> WebSocket -> mascot host -> expression state
```

---

## Gear & roles (locked)

| Gear | Role | Notes |
|---|---|---|
| Bass guitar | All keybinds: movement, shoot, abilities | Sustain=hold, pluck=tap; map by pitch |
| Logitech ball mic | Bass capture for pitch detection | Wired USB, 48 kHz, ~15–30 cm from strings; high-pass ~80 Hz |
| iPhone 16e | Camera feed (v1) | Optional tilt sensor deferred to Season 2 |
| Kick pedal | Turn left | E-kit module -> USB MIDI; hold=turn, release=stop |
| Hi-hat pedal | Turn right | Separate MIDI note number |
| Volume knob | Discrete switch: pause/menu/toggle | Fully off = Esc; demoted from steering permanently |
| Spare e-kit pads | Reaction triggers (Season 2 option) | MIDI note -> mascot expression |
| Pixel shark mascot | On-camera expression layer | Beside creator, never as creator |

---

## Software stack

| Layer | Library | Purpose |
|---|---|---|
| Audio capture | `sounddevice` (PortAudio) | Wired USB mic capture at 48 kHz |
| Pitch detection | `aubio` (YIN/autocorrelation) | Monophonic note -> note name |
| MIDI input | `python-rtmidi` | Kick + hi-hat pedals; spare pads later |
| Key/mouse injection | `python-xlib` | Key events / synthetic mouse-X turning |
| Mascot bridge | `websockets` | Hub events -> mascot expression states |
| Config | Per-game JSON profiles | Note->key tables, hold/tap thresholds, pedal bindings |
| Config UI | Tkinter or simple local web page | Live keymap editing, profile switching |

> **Platform note:** `python-xlib` targets X11. Wayland sessions will need a backend alternative (uinput/ydotool/portal strategy) behind the injector interface.

---

## Repository layout

```text
.
├── config/
│   ├── settings.example.json        # Runtime settings template
│   └── profiles/                    # Per-game note maps
│       ├── default.json
│       ├── deadlock_kelvin.json
│       ├── tf2.json
│       ├── cs2.json
│       ├── marvel_rivals.json
│       └── the_finals.json
├── docs/
│   ├── architecture.md              # Hot path, threading, safety rules
│   ├── episode-runbook.md           # Episode pipeline, gates, shoot checklist
│   └── kelvin-profile.md            # Episode 2 Deadlock/Kelvin build spec
├── mascot/
│   ├── assets/                      # SVG/PNG mascot states and background
│   └── host/                        # PTube/Flood Tuber/adapter notes
├── scripts/
│   ├── audio_probe.py               # Verify mic device/levels
│   ├── midi_probe.py                # Verify pedal MIDI notes
│   └── latency_bench.py             # G0 pluck-to-key measurement
├── src/bass_loaded/                 # Hub runtime (Python package)
│   ├── audio/                       # Capture + pitch detection
│   ├── midi/                        # Pedal reader
│   ├── mapping/                     # Profile models + note->action engine
│   ├── input/                       # Keyboard/mouse injection
│   ├── mascot/                      # WebSocket bridge + event/state model
│   ├── telemetry/                   # Latency tracker + JSONL logger
│   └── ui/                          # Live config/HUD UI
└── tests/                           # Unit/integration tests
```

---

## Planned setup

```bash
python -m venv .venv
source .venv/bin/activate
pip install -e .[dev]

cp config/settings.example.json config/settings.json
# Edit config/settings.json for your audio/MIDI devices

# Probes before first run
python scripts/audio_probe.py
python scripts/midi_probe.py

# Run hub
bass-loaded --settings config/settings.json --profile config/profiles/deadlock_kelvin.json
```

---

## Progression gates

No gate, no next episode.

| Gate | Requirement |
|---|---|
| **G0 — Bench** | End-to-end latency <=100 ms avg (75 ms target); wired path only; zero stuck keys; hot-path measurement logging in place |
| **G1 — Deadlock bots** | Easy + medium Bot Match completed; zero false-trigger cascades; 3 clean matches; Kelvin profile finalised |
| **G2 — TF2** | Casual server round completed clean |
| **G3 — CS2** | Casual/community servers confirmed current; keymap settled; one full warm-up |
| **G4 — Proton games** | Deadlock, Rivals, Finals launch-checked on machine within 48 h of each shoot |
| **M0 — Mascot bench** | All 4 states import cleanly into host app with no cropping/offset; hub -> WebSocket -> mascot trigger latency unnoticeable in test capture |

---

## Content integrity rules

- **Public build only.** No private/exclusive Deadlock test build content.
- **Ranked is off-limits.** Bots, Sandbox, casual/community only where synthetic input is involved.
- **Patch churn is real.** Re-verify keybinds/modes before every Deadlock session.
- **Crash discipline.** Bots until stability is proven; never live-match-test an unverified build.
- **Faceless identity.** Mascot never speaks for or replaces the creator.
- **Safety over spectacle.** Any anti-cheat event = full stop and reassess.

---

## Open decisions (before Week 1)

- [ ] Series name: *Bass-Loaded*, *Bass Cannon*, *Fret Fire*, *Low End Theory*
- [ ] HUD overlay of live note->key output (strongly recommended)
- [ ] Mascot host: PTube (plan A) vs Flood Tuber (fallback), confirmed during M0
- [ ] Episode 2 framing: keep Deadlock as calibration episode vs promote live Standard match if bot content lands well

---

## License / usage

Internal creator project during pre-production. Add an explicit license before publishing source publicly.
