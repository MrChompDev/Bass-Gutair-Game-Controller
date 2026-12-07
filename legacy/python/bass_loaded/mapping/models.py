from __future__ import annotations

from dataclasses import dataclass, field
from enum import StrEnum
from typing import Any


class ActionType(StrEnum):
    KEY_HOLD = "key_hold"
    KEY_TAP = "key_tap"
    KEY_TAP_OR_HOLD = "key_tap_or_hold"
    MOUSE_TURN = "mouse_turn"


@dataclass(slots=True)
class Action:
    type: ActionType
    key: str | None = None
    direction: str | None = None  # left/right for mouse_turn
    hold_threshold_ms: int = 150
    label: str = ""


@dataclass(slots=True)
class Profile:
    name: str
    description: str = ""
    game: str = ""
    notes: dict[str, Action] = field(default_factory=dict)
    pedals: dict[str, Action] = field(default_factory=dict)
    knob: dict[str, Action] = field(default_factory=dict)
    raw: dict[str, Any] = field(default_factory=dict)
