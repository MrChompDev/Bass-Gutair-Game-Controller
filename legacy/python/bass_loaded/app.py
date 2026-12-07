from __future__ import annotations

if __name__ == "__main__" and __package__ is None:
    import sys
    from pathlib import Path

    # Allow direct execution: python src/bass_loaded/app.py
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import argparse
import json
import logging
import queue
import signal
import threading
from pathlib import Path

from bass_loaded.audio.capture import AudioCapture
from bass_loaded.audio.pitch import PitchDetector
from bass_loaded.input.injector import InputInjector
from bass_loaded.mapping.engine import MappingEngine
from bass_loaded.mapping.profiles import load_profile
from bass_loaded.mascot.bridge import MascotBridge
from bass_loaded.midi.pedals import MidiPedalReader
from bass_loaded.telemetry.latency import LatencyTracker
from bass_loaded.telemetry.logger import EventLogger

log = logging.getLogger(__name__)


def load_settings(path: str | Path) -> dict:
    path = Path(path)
    if not path.exists():
        example = path.with_name("settings.example.json")
        raise FileNotFoundError(
            f"Settings file not found: {path}. "
            f"Copy {example} to {path} and edit device/profile settings."
        )
    with path.open("r", encoding="utf-8") as f:
        return json.load(f)


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description="Bass-Loaded hub")
    p.add_argument("--settings", default="config/settings.json", help="Path to settings JSON")
    p.add_argument("--profile", default=None, help="Override profile path")
    p.add_argument("--no-ui", action="store_true", help="Run headless (reserved)")
    p.add_argument("--bench", action="store_true", help="Enable verbose latency summary on exit")
    p.add_argument("--log-level", default="INFO", help="Logging level")
    return p


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    logging.basicConfig(
        level=getattr(logging, args.log_level.upper(), logging.INFO),
        format="%(asctime)s %(levelname)s %(name)s: %(message)s",
    )

    settings = load_settings(args.settings)
    profile_path = args.profile or settings.get("profile", "config/profiles/default.json")
    profile = load_profile(profile_path)

    events: queue.Queue = queue.Queue(maxsize=1024)
    stop = threading.Event()

    latency = LatencyTracker(window=settings.get("telemetry", {}).get("latency_window", 200))
    logger = EventLogger(
        settings.get("telemetry", {}).get("log_path", "logs/hub.jsonl"),
        enabled=settings.get("telemetry", {}).get("enabled", True),
    )
    injector = InputInjector(settings.get("input", {}), latency=latency, logger=logger)
    mapper = MappingEngine(profile=profile, injector=injector, latency=latency, logger=logger)
    mascot = MascotBridge(settings.get("mascot", {}), logger=logger)
    midi = MidiPedalReader(settings.get("midi", {}), mapper=mapper, logger=logger)
    pitch = PitchDetector(settings.get("pitch", {}), events=events, logger=logger)
    pitch.configure(
        sample_rate=int(settings.get("audio", {}).get("sample_rate", 48000)),
        hop_size=int(settings.get("audio", {}).get("hop_size", 256)),
    )
    audio = AudioCapture(settings.get("audio", {}), pitch=pitch, logger=logger)

    def shutdown(*_sig):
        log.info("Shutdown requested")
        stop.set()

    signal.signal(signal.SIGINT, shutdown)
    signal.signal(signal.SIGTERM, shutdown)

    log.info("Starting Bass-Loaded profile=%s", profile.name)
    mascot.start()
    midi.start()
    injector.start()
    audio.start()

    try:
        while not stop.is_set():
            try:
                evt = events.get(timeout=0.1)
            except queue.Empty:
                continue
            mapper.handle_note_event(evt)
            mascot.publish_from_hub_event(evt)
    finally:
        stop.set()
        audio.stop()
        midi.stop()
        injector.stop()
        mascot.stop()
        summary = latency.summary()
        logger.log("latency_summary", **summary)
        logger.close()
        print(f"Latency summary: {summary}")
    return 0
