from __future__ import annotations

SPECIAL_KEYSYMS = {
    "Escape": "Escape",
    "Shift_L": "Shift_L",
    "Shift_R": "Shift_R",
    "Control_L": "Control_L",
    "Control_R": "Control_R",
    "Alt_L": "Alt_L",
    "Alt_R": "Alt_R",
    "space": "space",
    "Return": "Return",
    "Tab": "Tab",
    "BackSpace": "BackSpace",
}


class KeyboardInjector:
    """X11 keyboard/mouse-button injector via python-xlib XTest extension.

    Note: X11 only. Wayland needs an alternate backend.
    """

    def __init__(self) -> None:
        self._display = None
        self._pressed: set[str] = set()
        self._x = None
        self._xk = None
        self._fake_input = None

    def _ensure_display(self):
        if self._display is not None:
            return
        try:
            from Xlib import XK, X
            from Xlib.display import Display
            from Xlib.ext.xtest import fake_input
        except Exception as e:  # pragma: no cover - environment dependent
            raise RuntimeError(
                "python-xlib/X11 backend unavailable. Ensure python-xlib is installed and "
                "an X11 DISPLAY is available."
            ) from e
        self._x = X
        self._xk = XK
        self._fake_input = fake_input
        self._display = Display()

    def _keysym(self, key: str) -> int:
        XK = self._xk
        name = SPECIAL_KEYSYMS.get(key, key)
        ks = XK.string_to_keysym(name)
        if ks == 0:
            ks = XK.string_to_keysym(name.lower())
        if ks == 0:
            # Try single-char
            if len(name) == 1:
                ks = XK.string_to_keysym(name)
        if ks == 0:
            raise ValueError(f"Unknown key: {key}")
        return ks

    def _keycode(self, key: str) -> int:
        self._ensure_display()
        keysym = self._keysym(key)
        keycode = self._display.keysym_to_keycode(keysym)
        if keycode == 0:
            raise ValueError(f"No keycode for key: {key}")
        return int(keycode)

    def down(self, key: str) -> None:
        if key in self._pressed:
            return
        self._ensure_display()
        if key == "mouse_left":
            self._fake_input(self._display, self._x.ButtonPress, 1)
            self._display.sync()
            self._pressed.add(key)
            return
        keycode = self._keycode(key)
        self._fake_input(self._display, self._x.KeyPress, keycode)
        self._display.sync()
        self._pressed.add(key)

    def up(self, key: str) -> None:
        if key not in self._pressed:
            return
        self._ensure_display()
        if key == "mouse_left":
            self._fake_input(self._display, self._x.ButtonRelease, 1)
            self._display.sync()
            self._pressed.discard(key)
            return
        keycode = self._keycode(key)
        self._fake_input(self._display, self._x.KeyRelease, keycode)
        self._display.sync()
        self._pressed.discard(key)

    def tap(self, key: str) -> None:
        # Simple tap; can add configurable delay if games miss it.
        self.down(key)
        self.up(key)

    def release_all(self) -> None:
        for key in list(self._pressed):
            try:
                self.up(key)
            except Exception:
                self._pressed.discard(key)

    def close(self) -> None:
        self.release_all()
        if self._display is not None:
            try:
                self._display.close()
            finally:
                self._display = None
