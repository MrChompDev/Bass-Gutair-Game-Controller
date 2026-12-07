from __future__ import annotations

import json
import threading
import time
from pathlib import Path
from typing import Any


class EventLogger:
    """Simple JSONL event logger. Keep it off the audio callback path."""

    def __init__(self, path: str | Path, enabled: bool = True) -> None:
        self.enabled = bool(enabled)
        self.path = Path(path)
        self._lock = threading.Lock()
        self._fp = None
        if self.enabled:
            self.path.parent.mkdir(parents=True, exist_ok=True)
            self._fp = self.path.open("a", encoding="utf-8")

    def log(self, event_type: str, **payload: Any) -> None:
        if not self.enabled or self._fp is None:
            return
        row = {"ts": time.time(), "type": event_type, **payload}
        line = json.dumps(row, ensure_ascii=False, default=str)
        with self._lock:
            self._fp.write(line + "\n")
            self._fp.flush()

    def close(self) -> None:
        with self._lock:
            if self._fp is not None:
                try:
                    self._fp.close()
                finally:
                    self._fp = None
