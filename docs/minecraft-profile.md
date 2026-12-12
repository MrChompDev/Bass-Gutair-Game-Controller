# Minecraft Profile — Java Edition

The Minecraft profile maps bass guitar notes to movement, mining, building, and inventory management. Pedals control camera turning.

---

## Keymap

### Movement (E string)

| Note | Position | Output | Behavior |
|---|---|---|---|
| E1 | Open E | `W` — walk forward | Hold |
| F1 | E, fret 1 | `A` — strafe left | Hold |
| F#1 | E, fret 2 | `S` — walk backward | Hold |
| G1 | E, fret 3 | `D` — strafe right | Hold |

### Combat & Building

| Note | Position | Output | Behavior |
|---|---|---|---|
| G#1 | E, fret 4 | Left mouse button | Hold to mine continuously |
| A1 | Open A | Right mouse button | Tap to place block / use item |
| A#1 | A, fret 1 | `Space` | Hold to jump / swim up / fly up |
| B1 | A, fret 2 | `Shift` | Hold to sneak / descend |

### Inventory

| Note | Position | Output | Behavior |
|---|---|---|---|
| C2 | A, fret 3 | `E` | Tap to open/close inventory |
| C#2 | A, fret 4 | `Q` | Tap to drop selected item |

### Hotbar Selection (A string frets 5+, D string)

| Note | Position | Output |
|---|---|---|
| D2 | A, fret 5 | Hotbar slot 1 |
| D#2 | A, fret 6 | Hotbar slot 2 |
| E2 | A, fret 7 | Hotbar slot 3 |
| F2 | A, fret 8 | Hotbar slot 4 |
| F#2 | A, fret 9 | Hotbar slot 5 |
| G2 | A, fret 10 | Hotbar slot 6 |
| G#2 | A, fret 11 | Hotbar slot 7 |
| A2 | A, fret 12 | Hotbar slot 8 |
| A#2 | A, fret 13 | Hotbar slot 9 |

### Pedals

- **Kick pedal:** Turn left (mouse-X while held)
- **Hi-hat pedal:** Turn right (mouse-X while held)

### Volume Knob

- **Fully off:** `Esc` — pause menu

---

## Usage

### Launch with Minecraft profile

```bash
# GUI mode
./target/release/bass-loaded --profile config/profiles/minecraft.json

# Headless mode
./target/release/bass-loaded --no-ui --profile config/profiles/minecraft.json

# Dry-run (no actual key/mouse input; for testing detection)
./target/release/bass-loaded --dry-run --profile config/profiles/minecraft.json
```

Or select **minecraft** from the profile dropdown in the GUI.

### Minecraft settings

Designed for **Minecraft Java Edition** default keybinds. If you've customized controls, either:

1. Reset to defaults in **Options → Controls**, or
2. Edit `config/profiles/minecraft.json` to match your custom bindings

Lower **mouse sensitivity** in Minecraft if pedal turning feels too fast.

### Playing tips

- **Mining:** Hold G#1 (E string fret 4) to continuously mine. The button stays pressed until you release the note.
- **Building:** Tap A1 (open A) to place blocks. Select hotbar slots with D2-A#2.
- **Parkour:** Hold A#1 (A fret 1) to jump; tap for single jumps.
- **Sneaking:** Hold B1 (A fret 2) to sneak — prevents falling off edges.
- **Inventory:** Tap C2 (A fret 3) to open; tap again to close.
- **Camera:** Use kick/hi-hat pedals for smooth turning while moving.

### Calibration routine

1. **Dry-run test:** `./target/release/bass-loaded --dry-run --profile config/profiles/minecraft.json` — verify all notes are detected
2. **Creative mode warmup:** Test movement, mining, building in a flat creative world
3. **Hotbar check:** Cycle through all 9 slots (D2-A#2)
4. **Pedal turning:** Verify kick turns left, hi-hat turns right
5. **Survival test:** Play 10 minutes in survival; confirm no stuck keys

---

## Profile JSON

See `config/profiles/minecraft.json` for the full profile definition.

---

## Limitations

- **Monophonic:** Only one note at a time. Chords won't work.
- **No mouse scroll:** Hotbar selection uses number keys (1-9), not scroll wheel.
- **No F3 debug:** F3 and other function keys not mapped in default profile.
- **No shift-click:** Shift-click inventory management requires holding B1 while clicking (not possible with monophonic input).

For advanced inventory management, use keyboard/mouse for those actions.

---

## Customization

Edit `config/profiles/minecraft.json` to:

- Rebind notes to different keys
- Change action types (`key_hold`, `key_tap`, `key_tap_or_hold`)
- Add more notes (up to G4 on a 24-fret bass)
- Adjust hold thresholds for tap-or-hold actions

After editing, the profile auto-reloads when selected from the dropdown, or restart the app.

---

## Troubleshooting

**Notes detected but nothing happens in Minecraft:**

This means input injection is unavailable. Check the GUI status bar:

- **Red banner "INPUT INJECTION UNAVAILABLE"** = Your Wayland compositor blocks synthetic input
- **Input: enabled (green)** = Injection is working; check Minecraft is focused
- **Input: disabled (dry run)** = You're in dry-run mode; restart without `--dry-run`

**Wayland solutions:**

1. **Log into an X11 session** (recommended):
   - Log out
   - Select "GNOME on Xorg" or "Plasma (X11)" at the login screen
   - Log in and run Bass-Loaded again

2. **Use a wlroots-based compositor:**
   - Install Sway or Hyprland
   - These support the virtual keyboard/pointer protocols Enigo needs

3. **Check current session type:**
   ```bash
   echo $XDG_SESSION_TYPE
   ```
   If it says `wayland`, injection likely won't work on GNOME.

**Notes not detected:**
- Check mic input: `Audio: listening: Yeti Orb` in status bar
- Play closer to mic or increase mic gain
- Check confidence meter — should be >0.8 for reliable detection

**Keys stuck:**
- Stop the app (Ctrl+C or Stop button)
- All held keys auto-release on shutdown
- If a key is stuck in-game, tap it manually to release

**Pedal turning too fast:**
- Lower `turn_mouse_dx_per_tick` in `config/settings.json` (default: 12)
- Or lower mouse sensitivity in Minecraft

**Hotbar slots not working:**
- Verify Minecraft is using default number key bindings
- Check that notes D2-A#2 are being detected in the GUI

---

## Future enhancements

Potential additions:

- F3 debug screen toggle (map to higher fret)
- Sprint key double-tap W emulation (requires state machine)
- Scroll wheel for hotbar (requires MIDI CC or knob integration)
- Creative flight double-space (requires tap-or-hold on A#1)
