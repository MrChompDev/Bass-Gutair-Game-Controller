from bass_loaded.telemetry.latency import LatencyTracker


def test_latency_summary_passes_g0_threshold():
    t = LatencyTracker(window=10)
    for _ in range(10):
        t.record(0.0, 0.080)  # 80ms
    s = t.summary()
    assert s["count"] == 10
    assert s["avg_ms"] <= 100.0
    assert s["g0_pass_avg_100ms"] is True


def test_latency_summary_empty():
    t = LatencyTracker(window=10)
    s = t.summary()
    assert s["count"] == 0
    assert s["g0_pass_avg_100ms"] is False
