from __future__ import annotations

import time
from dataclasses import asdict, dataclass, field
from typing import Any


@dataclass(slots=True)
class HubEvent:
    type: str                 # note_on, note_off, pedal, action, mascot
    t: float = field(default_factory=time.perf_counter)
    payload: dict[str, Any] = field(default_factory=dict)

    def to_dict(self) -> dict[str, Any]:
        return asdict(self)
