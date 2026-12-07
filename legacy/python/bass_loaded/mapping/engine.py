from __future__ import annotations

import time
from dataclasses import dataclass

from bass_loaded.audio.pitch import NoteEvent
from bass_loaded.input.injector import InputInjector
from bass_loaded.mapping.models import ActionType, Profile
from bass_loaded.telemetry.latency import LatencyTracker


@dataclass
class ActiveNote:
    note: str
    key: str
    t_on: float
    hold_emitted: bool = False


class MappingEngine:
    """Maps note/pedal events to input actions.

    Runs on the consumer thread, not the audio callback.
    """

    def __init__(
        self,
        profile: Profile,
        injector: InputInjector,
        latency: LatencyTracker,
        logger=None,
    ) -> None:
        self.profile = profile
        self.injector = injector
        self.latency = latency
        self.logger = logger
        self.active: dict[str, ActiveNote] = {}

    def handle_note_event(self, evt: NoteEvent) -> None:
        if evt.off:
            self._handle_off(evt)
            return

        action = self.profile.notes.get(evt.note)
        if action is None:
            # Unmapped note: if it's an onset, release active mapped holds to avoid stuck state.
            if evt.onset:
                self._release_other_active_notes(except_note=None)
            return

        # Monophonic safety: new onset should release other active hold notes.
        if evt.onset:
            self._release_other_active_notes(except_note=evt.note)

        if action.type == ActionType.KEY_HOLD:
            if evt.note not in self.active and action.key:
                self.injector.key_down(action.key)
                self.active[evt.note] = ActiveNote(note=evt.note, key=action.key, t_on=time.perf_counter())
                self.latency.record(evt.t_capture, time.perf_counter(), evt.note, "hold_down")

        elif action.type == ActionType.KEY_TAP:
            if evt.onset and action.key:
                self.injector.key_tap(action.key)
                self.latency.record(evt.t_capture, time.perf_counter(), evt.note, "tap")

        elif action.type == ActionType.KEY_TAP_OR_HOLD:
            if evt.onset and action.key and evt.note not in self.active:
                self.active[evt.note] = ActiveNote(note=evt.note, key=action.key, t_on=time.perf_counter())
            elif evt.note in self.active and action.key:
                active = self.active[evt.note]
                elapsed_ms = (time.perf_counter() - active.t_on) * 1000
                if not active.hold_emitted and elapsed_ms >= action.hold_threshold_ms:
                    self.injector.key_down(action.key)
                    active.hold_emitted = True
                    self.latency.record(evt.t_capture, time.perf_counter(), evt.note, "hold_threshold")

    def _release_other_active_notes(self, except_note: str | None) -> None:
        for note in list(self.active.keys()):
            if except_note is not None and note == except_note:
                continue
            action = self.profile.notes.get(note)
            if action is None:
                active = self.active.pop(note, None)
                if active:
                    self.injector.key_up(active.key)
                continue
            if action.type in (ActionType.KEY_HOLD, ActionType.KEY_TAP_OR_HOLD):
                self._release_active(note)

    def _release_active(self, note: str) -> None:
        active = self.active.pop(note, None)
        if active is None:
            return
        action = self.profile.notes.get(note)
        if action is None:
            self.injector.key_up(active.key)
            return
        if action.type == ActionType.KEY_HOLD:
            self.injector.key_up(active.key)
        elif action.type == ActionType.KEY_TAP_OR_HOLD and active.hold_emitted:
            self.injector.key_up(active.key)

    def _handle_off(self, evt: NoteEvent) -> None:
        active = self.active.pop(evt.note, None)
        if active is None:
            return
        action = self.profile.notes.get(evt.note)
        if action is None:
            self.injector.key_up(active.key)
            return

        if action.type == ActionType.KEY_HOLD:
            self.injector.key_up(active.key)
        elif action.type == ActionType.KEY_TAP_OR_HOLD:
            if active.hold_emitted:
                self.injector.key_up(active.key)
            else:
                # Short pluck: tap on release.
                self.injector.key_tap(active.key)
                self.latency.record(evt.t_capture, time.perf_counter(), evt.note, "tap_release")

    def handle_pedal(self, pedal: str, pressed: bool) -> None:
        action = self.profile.pedals.get(pedal)
        if action is None:
            return
        if action.type == ActionType.MOUSE_TURN and action.direction:
            self.injector.set_turn(action.direction, pressed)
        elif action.type in (ActionType.KEY_HOLD, ActionType.KEY_TAP_OR_HOLD) and action.key:
            if pressed:
                self.injector.key_down(action.key)
            else:
                self.injector.key_up(action.key)
        elif action.type == ActionType.KEY_TAP and action.key and pressed:
            self.injector.key_tap(action.key)
