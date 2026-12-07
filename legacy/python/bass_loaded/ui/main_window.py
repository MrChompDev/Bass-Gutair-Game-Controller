from __future__ import annotations

import tkinter as tk
from tkinter import ttk
from typing import Any


class MainWindow(tk.Tk):
    """Minimal live status/config UI.

    Keep audio/UI threads separate. UI should poll shared state or receive queued updates.
    """

    def __init__(self, app_state: Any = None) -> None:
        super().__init__()
        self.title("Bass-Loaded")
        self.geometry("900x560")
        self.app_state = app_state
        self.status = tk.StringVar(value="Idle")
        self.last_note = tk.StringVar(value="-")
        self.latency = tk.StringVar(value="avg: - ms")
        self._build()

    def _build(self) -> None:
        root = ttk.Frame(self, padding=12)
        root.pack(fill="both", expand=True)

        header = ttk.Frame(root)
        header.pack(fill="x")
        ttk.Label(header, text="Bass-Loaded Hub", font=("TkDefaultFont", 16, "bold")).pack(
            side="left"
        )
        ttk.Label(header, textvariable=self.status).pack(side="right")

        info = ttk.LabelFrame(root, text="Live status", padding=10)
        info.pack(fill="x", pady=(12, 8))
        ttk.Label(info, text="Last note:").grid(row=0, column=0, sticky="w")
        ttk.Label(info, textvariable=self.last_note).grid(row=0, column=1, sticky="w", padx=(8, 0))
        ttk.Label(info, text="Latency:").grid(row=1, column=0, sticky="w")
        ttk.Label(info, textvariable=self.latency).grid(row=1, column=1, sticky="w", padx=(8, 0))

        body = ttk.LabelFrame(root, text="Profiles / Mapping (TODO)", padding=10)
        body.pack(fill="both", expand=True, pady=(8, 0))
        ttk.Label(
            body,
            text=(
                "Planned: profile selector, note monitor, remap table, pedal bindings, "
                "mascot bridge status, and latency HUD."
            ),
            wraplength=820,
            justify="left",
        ).pack(anchor="w")

    def set_status(self, value: str) -> None:
        self.status.set(value)

    def set_last_note(self, value: str) -> None:
        self.last_note.set(value)

    def set_latency(self, avg_ms: float | None) -> None:
        if avg_ms is None:
            self.latency.set("avg: - ms")
        else:
            self.latency.set(f"avg: {avg_ms:.1f} ms")
