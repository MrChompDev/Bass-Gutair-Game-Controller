from __future__ import annotations

from enum import StrEnum


class MascotState(StrEnum):
    NEUTRAL = "neutral"
    TALKING = "talking"
    EXCITED = "excited"
    BLINK = "blink"
    SAD = "sad"
    HYPE = "hype"
