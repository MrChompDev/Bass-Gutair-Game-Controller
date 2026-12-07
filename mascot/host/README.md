# Mascot Host Notes

This directory documents how the Bass-Loaded hub drives the pixel-shark mascot. The mascot is an **on-camera expression layer beside the creator** — never the creator, never a VTuber identity.

---

## Identity rule

- The shark emotes; the creator's voice and commentary remain the face.
- No camera face tracking, no avatar-as-self, no character voice, no avatar-first branding.
- The mascot reacts to hub events (notes/pedals/game cues), not to "being" the player.

---

## Art kit (expected assets)

Place source/exported assets in `../assets/`.

| State | File | Description |
|---|---|---|
| Neutral | `shark_neutral.svg/png` | Mouth closed, teeth peeking |
| Talking | `shark_talk.svg/png` | Medium open mouth, blabbing |
| Excited | `shark_excited.svg/png` | Full snarl grin (logo face) |
| Blink | `shark_blink.svg/png` | Eyes shut |
| Background | `bg_main.svg/png` | 1920x1080 navy gradient, pixel grid, cyan accents, radial spot, optional LIVE dot |

### Palette
- Slate grey `#5A6A7A`
- White jaw
- Navy jacket `#1A233A`
- Red tongue `#D92A2A`
- Dark mouth `#2A0F14`
- Black dot eyes `#101820`

### Conversion (SVG -> PNG)
```bash
rsvg-convert -w 500 -h 500 shark_neutral.svg -o shark_neutral.png
# or
inkscape shark_neutral.svg --export-type=png --export-width=500 --export-height=500
```

Rules: nearest-neighbour only, no anti-aliasing; identical canvas size for all states; naming must match the host app convention.

---

## Host options

| Tool | Role | Why |
|---|---|---|
| **PTube** (plan A) | Primary mascot host | Native Linux AppImage/.deb; 5 states + motion presets; APNG/GIF support; accepts triggers |
| **Flood Tuber** (fallback) | OBS plugin alternative | Lives inside OBS; auto-blink/random actions; APNG/WebP/GIF support; GPLv2 |
| **animaEngine / Shijima-Qt** | Season 2 evolution | Desktop-pet physics; mascot with a life |
| **veadotube full** | Reference benchmark only | Useful for trigger requirement comparison; not chosen host |

Decision gate: **M0** confirms host import, naming, cropping/offset, and trigger latency.

---

## Hub -> mascot event contract

The hub publishes JSON over WebSocket (`ws://127.0.0.1:8765` by default).

### Message shape

```json
{
  "type": "mascot",
  "state": "excited",
  "source": "note_on",
  "note": "A1",
  "t": 123456.789
}
```

### Core states
- `neutral`
- `talking`
- `excited`
- `blink`

### Optional states
- `sad` - player eliminated / fail moment
- `hype` - kill / round win

---

## Trigger map (v1)

| Trigger | Source | Mascot state | Notes |
|---|---|---|---|
| Pluck in action zone | Hub note event | `excited` | Brief pulse, return to neutral/idle |
| Player eliminated | Manual/game hook | `sad` | Manual hotkey acceptable in v1 |
| Kill / round win | Manual/game hook | `hype` | Manual hotkey acceptable in v1 |
| Kick pedal | MIDI | glance left / nudge | Can be motion preset or state |
| Hi-hat pedal | MIDI | glance right / nudge | Can be motion preset or state |
| Commentary beat | Push-to-talk key | `talking` | Avoid mic-amplitude if bass bleeds |
| Idle | App default | `blink` + `neutral` | Auto-blink timer |

---

## Mic-sharing rule

The mic hears bass, not just voice. Two safe options:

1. **Lean into it:** mascot "jams" with bass — feature, not bug.
2. **Decouple mouth from mic amplitude:** drive `talking` from push-to-talk or hub events so the mascot reacts to intentional cues, not bass bleed.

Do not use camera face tracking. Do not make mascot mouth a fake "face cam".

---

## M0 acceptance checklist

```text
[ ] All 4 core states imported (neutral/talking/excited/blink)
[ ] No cropping/offset; identical canvas alignment
[ ] Transparent background renders correctly in OBS
[ ] Hub WebSocket event reaches host/adapter
[ ] Trigger latency unnoticeable in test capture
[ ] Idle blink works
[ ] Push-to-talk or hub-driven talking works without bass bleed issue
[ ] Fallback host tested if plan A has compatibility issues
```