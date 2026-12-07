"""G0 latency bench summary helper.

Consumes JSONL telemetry emitted by the hub and prints avg/p95/max and G0 pass/fail.
"""

from __future__ import annotations

import json
from pathlib import Path
from statistics import fmean


def summarize(jsonl_path: str | Path) -> dict:
    path = Path(jsonl_path)
    if not path.exists():
        return {"status": "missing", "path": str(path), "count": 0, "g0_pass_avg_100ms": False}

    latencies: list[float] = []
    for line in path.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        try:
            row = json.loads(line)
        except json.JSONDecodeError:
            continue
        if row.get("type") == "latency_summary":
            # If hub already logged summary, include it.
            return {"status": "ok", "path": str(path), **{k: v for k, v in row.items() if k != "type"}}
        if row.get("type") == "latency_sample" and "ms" in row:
            latencies.append(float(row["ms"]))

    if not latencies:
        return {"status": "no_samples", "path": str(path), "count": 0, "g0_pass_avg_100ms": False}

    vals = sorted(latencies)
    p95_idx = min(len(vals) - 1, int(len(vals) * 0.95))
    avg = fmean(vals)
    return {
        "status": "ok",
        "path": str(path),
        "count": len(vals),
        "avg_ms": round(avg, 2),
        "p95_ms": round(vals[p95_idx], 2),
        "max_ms": round(max(vals), 2),
        "min_ms": round(min(vals), 2),
        "g0_pass_avg_100ms": avg <= 100.0,
    }


if __name__ == "__main__":
    print(json.dumps(summarize("logs/hub.jsonl"), indent=2))
