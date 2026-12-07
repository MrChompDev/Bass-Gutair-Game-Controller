import time

from bass_loaded.audio.pitch import NoteEvent
from bass_loaded.mapping.engine import MappingEngine
from bass_loaded.mapping.models import Action, ActionType, Profile
from bass_loaded.telemetry.latency import LatencyTracker


class FakeInjector:
    def __init__(self):
        self.events = []

    def key_down(self, key):
        self.events.append(("down", key))

    def key_up(self, key):
        self.events.append(("up", key))

    def key_tap(self, key):
        self.events.append(("tap", key))

    def set_turn(self, direction, active):
        self.events.append(("turn", direction, active))


def make_profile():
    return Profile(
        name="test",
        notes={
            "E1": Action(type=ActionType.KEY_HOLD, key="w"),
            "A1": Action(type=ActionType.KEY_TAP, key="1"),
            "B1": Action(type=ActionType.KEY_TAP_OR_HOLD, key="3", hold_threshold_ms=150),
        },
        pedals={
            "kick": Action(type=ActionType.MOUSE_TURN, direction="left"),
        },
    )


def test_hold_note_down_and_up():
    inj = FakeInjector()
    engine = MappingEngine(make_profile(), inj, LatencyTracker())
    t = time.perf_counter()
    engine.handle_note_event(NoteEvent(note="E1", midi=28, confidence=0.9, velocity=0.9, t_capture=t, t_detect=t, onset=True))
    engine.handle_note_event(NoteEvent(note="E1", midi=-1, confidence=0.0, velocity=0.0, t_capture=t, t_detect=t, onset=False, off=True))
    assert inj.events == [("down", "w"), ("up", "w")]


def test_tap_note_on_onset():
    inj = FakeInjector()
    engine = MappingEngine(make_profile(), inj, LatencyTracker())
    t = time.perf_counter()
    engine.handle_note_event(NoteEvent(note="A1", midi=33, confidence=0.9, velocity=0.9, t_capture=t, t_detect=t, onset=True))
    assert inj.events == [("tap", "1")]


def test_tap_or_hold_short_pluck_taps_on_release():
    inj = FakeInjector()
    engine = MappingEngine(make_profile(), inj, LatencyTracker())
    t = time.perf_counter()
    engine.handle_note_event(NoteEvent(note="B1", midi=35, confidence=0.9, velocity=0.9, t_capture=t, t_detect=t, onset=True))
    engine.handle_note_event(NoteEvent(note="B1", midi=-1, confidence=0.0, velocity=0.0, t_capture=t + 0.05, t_detect=t + 0.05, onset=False, off=True))
    assert inj.events == [("tap", "3")]


def test_pedal_turn():
    inj = FakeInjector()
    engine = MappingEngine(make_profile(), inj, LatencyTracker())
    engine.handle_pedal("kick", True)
    engine.handle_pedal("kick", False)
    assert inj.events == [("turn", "left", True), ("turn", "left", False)]
