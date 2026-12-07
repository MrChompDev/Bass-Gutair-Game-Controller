"""Reusable UI widgets for Bass-Loaded.

Placeholder module for future: profile table, note monitor, latency sparkline, mascot status.
"""

from __future__ import annotations

from tkinter import ttk


class StatusBadge(ttk.Label):
    def set_ok(self, text: str = "OK") -> None:
        self.config(text=text)

    def set_warn(self, text: str = "WARN") -> None:
        self.config(text=text)

    def set_error(self, text: str = "ERROR") -> None:
        self.config(text=text)
