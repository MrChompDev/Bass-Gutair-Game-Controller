from __future__ import annotations

import json
from pathlib import Path
from typing import Any

from .models import Action, ActionType, Profile


def _parse_action(data: dict[str, Any]) -> Action:
    return Action(
        type=ActionType(data["action"]),
        key=data.get("key"),
        direction=data.get("direction"),
        hold_threshold_ms=int(data.get("hold_threshold_ms", 150)),
        label=str(data.get("label", data.get("tap_label", ""))),
    )


def load_profile(path: str | Path) -> Profile:
    path = Path(path)
    with path.open("r", encoding="utf-8") as f:
        raw = json.load(f)
    return Profile(
        name=raw.get("name", path.stem),
        description=raw.get("description", ""),
        game=raw.get("game", ""),
        notes={n: _parse_action(a) for n, a in raw.get("notes", {}).items()},
        pedals={n: _parse_action(a) for n, a in raw.get("pedals", {}).items()},
        knob={n: _parse_action(a) for n, a in raw.get("knob", {}).items()},
        raw=raw,
    )
