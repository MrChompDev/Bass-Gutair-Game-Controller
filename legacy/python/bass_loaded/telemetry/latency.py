from __future__ import annotations

import statistics
import time
from collections import deque
from dataclasses import dataclass


@dataclass(slots=True)
class LatencySample:
    ms: float
    note: str
    action: str


class LatencyTracker:
    """Tracks pluck-to-key latency. G0 target: <=100ms avg, 75ms stretch."""

    def __init__(self, window: int = 200) -> None:
        self.samples: deque[LatencySample] = deque(maxlen=max(1, int(window)))

    def record(
        self,
        t_start: float,
        t_end: float | None = None,
        note: str = "",
        action: str = "",
    ) -> float:
        t_end = time.perf_counter() if t_end is None else t_end
        ms = max(0.0, (t_end - t_start) * 1000.0)
        self.samples.append(LatencySample(ms=ms, note=note, action=action))
        return ms

    def summary(self) -> dict:
        if not self.samples:
            return {"count": 0, "g0_pass_avg_100ms": False}
        vals = [s.ms for s in self.samples]
        vals_sorted = sorted(vals)
        p95_idx = min(len(vals_sorted) - 1, int(len(vals_sorted) * 0.95))
        avg = statistics.fmean(vals)
        return {
            "count": len(vals),
            "avg_ms": round(avg, 2),
            "p95_ms": round(vals_sorted[p95_idx], 2),
            "max_ms": round(max(vals), 2),
            "min_ms": round(min(vals), 2),
            "g0_pass_avg_100ms": avg <= 100.0,
        }
