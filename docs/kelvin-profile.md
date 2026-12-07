# Kelvin Profile — Deadlock (Episode 2)

Kelvin is the Episode 2 "first light" hero for Bass-Loaded. The profile is designed around bass strengths: one dominant note at a time, deliberate plucks, and sustained holds.

---

## Why Kelvin

| Trait | Why it suits the bass |
|---|---|
| Semi-auto gun (3.81 shots/s, 14-round mag) | Fire rate matches bass pluck rate; no spam pressure |
| Frost Grenade (2 charges, 30s cooldown) | Cast-and-forget; pluck and return to movement |
| Arctic Beam (5s channel, 28s cooldown) | Roots you while channelling; hides one-note-at-a-time limit |
| Ice Path (8s trail, 50s cooldown) | Natural pluck/press-again pairing (create -> cancel) |
| Frozen Shelter (ult, 190s cooldown) | 5-second panic-button ult; flashiest macro available |
| Low mechanical complexity (rated 2; ~55% win rate, community data) | Forgiving on camera; zoning/support tempo, not twitch aim |

**Content hook:** "The ice hero, played by a bass."

---

## In-game settings (required)

Set these before filming or calibration:

- **Settings -> Keybinds -> Ability casting:** `Instant Cast`
- **Alternate cast mode:** `Press and Hold`
- **Alternate cast hold:** `0.15 s` default

### Musical extra
- **Short pluck on A1:** Frost Grenade targeted cast.
- **Sustain A1 > ~150 ms:** self-cast at feet (heal + lane partner heal).

> Do **not** mix Quick Cast with Press and Hold. Keep everything Instant Cast.

---

## Starter keymap (E and A strings, frets 0-5)

Profile file: `config/profiles/deadlock_kelvin.json`

| Note | Position | Output | Action type |
|---|---|---|---|
| E1 | Open E | `W` — walk forward | hold |
| F1 | E, fret 1 | `A` — strafe left | hold |
| F#1 | E, fret 2 | `S` — walk back | hold |
| G1 | E, fret 3 | `D` — strafe right | hold |
| G#1 | E, fret 4 | Fire (pluck = shot, hold = auto-fire) | hold / mouse_left |
| A1 | Open A (also 5th fret E — same pitch) | Ability 1 — Frost Grenade | tap or hold (>150ms self-cast) |
| A#1 | A, fret 1 | Ability 2 — Ice Path (create/cancel) | tap |
| B1 | A, fret 2 | Ability 3 — Arctic Beam | tap |
| C2 | A, fret 3 | `R` — reload | tap |
| C#2 | A, fret 4 | `Q` — melee | tap |
| D2 | A, fret 5 | `Shift` — dash (incl. up/down on Ice Path) | hold |

### Pedals
- **Kick pedal:** turn left (synthetic mouse-X while held)
- **Hi-hat pedal:** turn right (synthetic mouse-X while held)

### Volume knob
- **Fully off:** `Esc` — opens menu; also the path to the Player Feedback button.

---

## Profile JSON (reference)

```json
{
  "name": "deadlock_kelvin",
  "description": "Episode 2 Kelvin starter profile - E and A strings, frets 0-5",
  "game": "Deadlock",
  "settings_required": {
    "ability_casting": "Instant Cast",
    "alternate_cast_mode": "Press and Hold",
    "alternate_cast_hold_s": 0.15
  },
  "notes": {
    "E1":  { "action": "key_hold", "key": "w", "label": "Walk forward" },
    "F1":  { "action": "key_hold", "key": "a", "label": "Strafe left" },
    "F#1": { "action": "key_hold", "key": "s", "label": "Walk back" },
    "G1":  { "action": "key_hold", "key": "d", "label": "Strafe right" },
    "G#1": { "action": "key_hold", "key": "mouse_left", "label": "Fire (pluck=shot, hold=auto)" },
    "A1":  { "action": "key_tap_or_hold", "key": "1", "tap_label": "Frost Grenade", "hold_label": "Self-cast Frost Grenade", "hold_threshold_ms": 150 },
    "A#1": { "action": "key_tap", "key": "2", "label": "Ice Path (create/cancel)" },
    "B1":  { "action": "key_tap", "key": "3", "label": "Arctic Beam" },
    "C2":  { "action": "key_tap", "key": "r", "label": "Reload" },
    "C#2": { "action": "key_tap", "key": "q", "label": "Melee" },
    "D2":  { "action": "key_hold", "key": "Shift_L", "label": "Dash / Ice Path vertical" }
  },
  "pedals": {
    "kick":  { "action": "mouse_turn", "direction": "left",  "label": "Turn left" },
    "hihat": { "action": "mouse_turn", "direction": "right", "label": "Turn right" }
  },
  "knob": {
    "off": { "action": "key_tap", "key": "Escape", "label": "Menu / Player Feedback path" }
  }
}
```

---

## Calibration routine

1. **Sandbox/no-cooldown warmup:** verify each note triggers the expected action.
2. **Hold/tap split:** confirm A1 short pluck vs >150ms sustain behavior.
3. **Fire feel:** G#1 pluck for single shots, hold for auto-fire; check no stuck mouse button.
4. **Pedal turn:** kick/hihat produce smooth mouse-X; release stops immediately.
5. **Stress test:** fast E1-F1-F#1-G1 movement loop for 60s; zero stuck keys.
6. **Bot match proof:** 3 clean easy/medium bot matches before "real" recording.

---

## Built-in content beats

- **"The ice hero, played by a bass"** — title-ready hook.
- **Player Feedback button mid-match:** knob to zero -> Esc menu -> submit: *"Request: native bass-guitar keybind support for Kelvin"*.
- **The dome moment:** one continuous take: Arctic Beam -> pedal-turn -> Frozen Shelter. Episode 2 thumbnail candidate.

---

## Known risks / patch watch

- **Bi-weekly patch churn:** re-verify keybinds, cooldowns, and ability behavior before every Deadlock session.
- **Proton stability:** validate `vm.max_map_count`, Vulkan args, and 3 clean bot matches after updates.
- **Public build only:** never show private/exclusive test build content.
- **Ranked off-limits:** Bot Match + Sandbox for calibration; casual only if explicitly cleared by safety rules. No ranked. No Premier. No competitive matchmaking.