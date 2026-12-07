from __future__ import annotations

import queue
import threading
from typing import Any

from .keyboard import KeyboardInjector
from .mouse import MouseTurner


class InputInjector:
    """Single-threaded input event consumer.

    Games see standard input events only. All injected events go through this queue.
    """

    def __init__(self, config: dict[str, Any], latency=None, logger=None) -> None:
        self.cfg = config
        self.latency = latency
        self.logger = logger
        self.q: queue.Queue[tuple[str, str]] = queue.Queue(maxsize=2048)
        self._stop = threading.Event()
        self._thread = threading.Thread(target=self._run, name="input-injector", daemon=True)
        self.keyboard = KeyboardInjector()
        self.mouse = MouseTurner(
            dx_per_tick=int(config.get("turn_mouse_dx_per_tick", 12)),
            tick_ms=int(config.get("turn_tick_ms", 8)),
        )

    def start(self) -> None:
        if not self._thread.is_alive():
            self._thread.start()
        self.mouse.start()

    def stop(self) -> None:
        self._stop.set()
        self.mouse.stop()
        if self._thread.is_alive():
            self._thread.join(timeout=1.0)
        try:
            self.keyboard.release_all()
            self.keyboard.close()
        except Exception:
            pass

    def key_down(self, key: str) -> None:
        self._put(("down", key))

    def key_up(self, key: str) -> None:
        self._put(("up", key))

    def key_tap(self, key: str) -> None:
        self._put(("tap", key))

    def set_turn(self, direction: str, active: bool) -> None:
        self.mouse.set_direction(direction if active else None)

    def _put(self, item: tuple[str, str]) -> None:
        try:
            self.q.put_nowait(item)
        except queue.Full:
            if self.logger:
                self.logger.log("input_queue_full", item=item)

    def _run(self) -> None:
        while not self._stop.is_set():
            try:
                cmd, key = self.q.get(timeout=0.05)
            except queue.Empty:
                continue
            try:
                if cmd == "down":
                    self.keyboard.down(key)
                elif cmd == "up":
                    self.keyboard.up(key)
                elif cmd == "tap":
                    self.keyboard.tap(key)
            except Exception as e:
                if self.logger:
                    self.logger.log("input_error", cmd=cmd, key=key, error=str(e))
