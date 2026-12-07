# Episode Runbook

Operational checklist for the 6-video Bass-Loaded series. This runbook is designed to prevent anti-cheat risk, patch-breakage surprises, and on-camera technical failures.

---

## Global rules (apply every episode)

### Safety / integrity
- **No ranked or competitive matchmaking** in any game.
- **No private/exclusive Deadlock test build content.** Public build only.
- **No anti-cheat events.** Any event = full stop, document, reassess before next shoot.
- **No stuck keys / no stuck turn.** Kill-switch test before and after every session.
- **Casual etiquette.** No grief engagement; mute/ignore; don't make other players the content.

### Technical
- Re-verify profile keybinds before every session.
- Run audio and MIDI probes after any OS/device change.
- Record a local latency/telemetry log for every shoot.
- Keep a "known good" profile copy before experimenting.
- Confirm Proton launch for Proton games **within 48 hours** of shoot.

### Production
- Capture clean HUD/overlay footage if HUD overlay decision is enabled.
- Record a dry-run clip before the "real" take.
- Keep one take where the bass input is audible/visible for credibility.
- Log failures as content beats, not just bugs.

---

## Pre-shoot checklist

```text
[ ] Correct profile loaded
[ ] Audio device selected (wired USB mic, 48 kHz)
[ ] Mic position checked (~15-30 cm from strings)
[ ] High-pass/noise gate settings confirmed
[ ] MIDI pedals detected (kick/hihat note numbers correct)
[ ] Knob/Esc mapping works
[ ] No stuck keys after rapid pluck test
[ ] Latency log enabled
[ ] Mascot bridge running and receiving events (if used)
[ ] OBS scene/source check (game, mascot, overlay, mic)
[ ] Game mode is safe (bot/sandbox/casual/community; never ranked)
[ ] Patch/update check complete
```

---

## Episode 1 — THE BUILD (main video)

**Target:** 12-18 min + 45s vertical from money shot.

### Goal
Prove the hub works end-to-end and establish the series identity: faceless creator, hardware-meets-games, bass plays game + mascot.

### Beats
1. **Cold open money shot** (filmed last): obvious bass-driven gameplay moment.
2. **Channel pivot:** faceless game-dev channel relaunch.
3. **Concept:** one dominant pitch at a time -> sustain hold, pluck tap.
4. **Gear tour:** bass, ball mic, iPhone 16e, e-kit pedals, volume knob gag, shark mascot.
5. **Hardware build:** mic placement, before/after detection readout.
6. **Software hub demo:** note->key, hold vs tap, live remap, pedal path, WebSocket mascot preview.
7. **Calibration failure reel:** include 3 of: slide slop, knob end-stop gag, stuck key, false trigger.
8. **Mascot reveal:** neutral/talking/excited/blink; bass-driven expressions.
9. **Honest verdict:** what worked, what sucked, what's next.
10. **Roadmap + CTA:** Episode 2 Deadlock/Kelvin tease.

### Gate
- **G0 — Bench:** end-to-end latency <=100 ms avg (75 ms target); wired path only; zero stuck keys; hot-path measurement logging in place.
- **M0 — Mascot bench:** all 4 states import cleanly, no cropping/offset; hub->WS->mascot latency unnoticeable.

### Capture checklist
- [ ] Pluck-to-key overlay/readout visible
- [ ] Before/after detection clip
- [ ] Live remap moment
- [ ] At least 3 calibration failures
- [ ] Mascot state demo triggered by bass/pedals
- [ ] Clean end card with Deadlock teaser

---

## Episode 2 — DEADLOCK: FIRST LIGHT (Kelvin)

**Role:** calibration + first real gameplay episode.

### Pre-episode requirements
- G0 and M0 passed.
- Deadlock installed and launch-verified on current machine.
- Proton stability stack applied if needed (`vm.max_map_count >= 1048576`; `-vulkan` if appropriate).
- Streamer Mode enabled as needed for public content.
- 3 clean bot matches before filming "real" takes.

### Beats
1. **Access/setup story:** existing public playtester identity, public build only, Proton setup.
2. **Sandbox calibration:** no-cooldown feel, DPS meter, outtakes.
3. **Bot matches:** easy -> medium, three clean runs.
4. **Kelvin keymap walkthrough:** E/A strings frets 0-5, hold/tap, pedal turning.
5. **Dome moment money shot:** one continuous take — Arctic Beam -> pedal-turn -> Frozen Shelter.
6. **Player Feedback segment:** knob to zero/Esc path, submit "Request: native bass-guitar keybind support for Kelvin".
7. **Honest verdict + Season 2 hook:** casual Standard multiplayer candidate.

### Gate
- **G1 — Deadlock bots:** easy+medium Bot Match completed; zero false-trigger cascades; 3 clean matches; Kelvin profile finalized.

### Kelvin-specific checks
- [ ] Instant Cast enabled
- [ ] Alternate Cast Mode = Press and Hold (0.15s)
- [ ] A1 short pluck = Frost Grenade
- [ ] A1 sustain >150ms = self-cast
- [ ] D2 Shift works for dash/Ice Path vertical
- [ ] No Quick Cast + Press-and-Hold mix

---

## Episode 3 — TEAM FORTRESS 2 (public debut)

**Role:** first public live-lobby test of full rig.

### Beats
1. Why TF2 first: iconic, slower pace, forgiving casual servers.
2. Keymap: movement on bass, class abilities on plucks, taunt bind for comedy.
3. Casual servers only.
4. One full clean round.
5. Mascot in live lobby test.

### Gate
- **G2 — TF2:** casual server round completed clean.

### Capture checklist
- [ ] Class ability bind payoff
- [ ] Taunt bind moment
- [ ] One clean round start-to-finish
- [ ] No stuck key/turn incidents

---

## Episode 4 — COUNTER-STRIKE 2 (headline act)

**Role:** max recognition; high-risk perception, strict safety.

### Beats
1. "#1 game on Steam, played with a bass."
2. Movement + shoot/reload on bass; pedals turn. Fallback: pedals strafe if mouse-look conflicts.
3. Casual/community servers only. **Never ranked/Premier.**
4. Winning a casual match with a clean bass-driven play.

### Gate
- **G3 — CS2:** casual/community servers confirmed current; keymap settled; one full warm-up.

### Capture checklist
- [ ] Warm-up footage proving control
- [ ] One clean round/play
- [ ] No matchmaking restriction, no anti-cheat event
- [ ] Fallback pedal mapping tested before shoot

---

## Episode 5 — MARVEL RIVALS (Proton risk game)

**Role:** mainstream hero-shooter recognition; ability casting from fretboard.

### Beats
1. Hero ability mapping on fretboard.
2. 48-hour pre-shoot launch verification.
3. Swap-ready with Episode 6 if Proton breaks.

### Gate
- **G4 — Proton games:** launch-checked within 48h of shoot.

### Capture checklist
- [ ] Launch verification recorded in notes/log
- [ ] Ability cast timing feels readable on camera
- [ ] Backup episode plan ready (swap with Finals)

---

## Episode 6 — THE FINALS (closer)

**Role:** destruction-heavy chaos, season closer.

### Beats
1. Destruction-heavy arena chaos.
2. Same Proton verification discipline.
3. Close with outtakes, season metrics, community poll for Season 2.

### Gate
- **G4 — Proton games:** launch-checked within 48h of shoot.

### Season 2 poll candidates
- Deadlock casual Standard multiplayer
- Rust rewrite episode
- Desktop-pet mascot upgrade
- Spare-pad reaction triggers

---

## Incident / stop conditions

Stop filming and reassess immediately if any of these occur:

| Condition | Action |
|---|---|
| Anti-cheat warning/event | Stop session, preserve logs/screenshots, do not reattempt until reviewed |
| Stuck key or runaway turn | Hit kill switch/Esc mapping, release all keys, log incident |
| Matchmaking restriction/crash loop | Stop live gameplay; return to bots/sandbox verification |
| Proton regression | Swap episode order or fall back to verified game |
| Private build content appears | Stop recording, scrub footage, confirm public build only |

---

## Post-shoot log template

```text
Date:
Episode/Game:
Profile version:
Build/commit:
Audio device / blocksize / hop:
Latency avg/p95/max:
Stuck keys: yes/no
False triggers: yes/no
Anti-cheat events: yes/no
Crashes/match restrictions: yes/no
Mascot trigger accuracy estimate:
Best clip:
Bugs found:
Profile changes made:
Next gate status:
```