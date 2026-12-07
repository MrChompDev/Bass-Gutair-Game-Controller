from __future__ import annotations

import threading
import time


class MouseTurner:
    """Emits synthetic relative mouse movement while a pedal direction is active."""

    def __init__(self, dx_per_tick: int = 12, tick_ms: int = 8) -> None:
        self.dx_per_tick = int(dx_per_tick)
        self.tick_ms = int(tick_ms)
        self._direction: str | None = None
        self._lock = threading.Lock()
        self._stop = threading.Event()
        self._thread = threading.Thread(target=self._run, name="mouse-turn", daemon=True)
        self._display = None
        self._x = None
        self._fake_input = None

    def _ensure_display(self):
        if self._display is not None:
            return
        try:
            from Xlib import X
            from Xlib.display import Display
            from Xlib.ext.xtest import fake_input
        except Exception as e:  # pragma: no cover
            raise RuntimeError(
                "python-xlib/X11 backend unavailable. Ensure python-xlib is installed and "
                "an X11 DISPLAY is available."
            ) from e
        self._x = X
        self._fake_input = fake_input
        self._display = Display()

    def start(self) -> None:
        if not self._thread.is_alive():
            self._thread.start()

    def stop(self) -> None:
        self._stop.set()
        if self._thread.is_alive():
            self._thread.join(timeout=1.0)
        if self._display is not None:
            try:
                self._display.close()
            finally:
                self._display = None

    def set_direction(self, direction: str | None) -> None:
        with self._lock:
            self._direction = direction

    def _run(self) -> None:
        while not self._stop.is_set():
            with self._lock:
                direction = self._direction
            if direction is None:
                time.sleep(self.tick_ms / 1000)
                continue
            try:
                self._ensure_display()
                dx = -self.dx_per_tick if direction == "left" else self.dx_per_tick
                # detail=1 means relative motion for XTest MotionNotify.
                self._fake_input(self._display, self._x.MotionNotify, 1, x=dx, y=0)
                self._display.sync()
            except Exception:
                # Avoid killing the thread on transient X errors; log in production.
                pass
            time.sleep(self.tick_ms / 1000)
