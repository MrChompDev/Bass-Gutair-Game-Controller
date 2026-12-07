from __future__ import annotations

import logging
from typing import Any

log = logging.getLogger(__name__)


class MidiPedalReader:
    """Reads kick/hihat pedal MIDI notes and forwards to mapping engine."""

    def __init__(self, config: dict[str, Any], mapper, logger=None) -> None:
        self.cfg = config
        self.mapper = mapper
        self.logger = logger
        self._midiin: Any = None

    def start(self) -> None:
        if not self.cfg.get("enabled", True):
            return
        try:
            import rtmidi  # type: ignore
        except Exception as e:  # pragma: no cover - environment dependent
            raise RuntimeError(
                "python-rtmidi is required for MIDI pedal input. Install project dependencies."
            ) from e

        midiin = rtmidi.MidiIn()
        ports = midiin.get_ports()
        if not ports:
            log.warning("No MIDI ports found")
            if self.logger:
                self.logger.log("midi_no_ports")
            return

        idx = self._select_port(ports)
        midiin.open_port(idx)
        midiin.set_callback(self._on_message)
        midiin.ignore_types(sysex=True, timing=True, active_sense=True)
        self._midiin = midiin
        log.info("MIDI pedal reader opened: %s", ports[idx])
        if self.logger:
            self.logger.log("midi_start", port=ports[idx], index=idx)

    def _select_port(self, ports: list[str]) -> int:
        needle = self.cfg.get("port_name_contains")
        if needle:
            needle_l = str(needle).lower()
            for i, name in enumerate(ports):
                if needle_l in name.lower():
                    return i
        return 0

    def _on_message(self, event, _data=None) -> None:
        message, _delta = event
        if len(message) < 3:
            return
        status, note, velocity = int(message[0]), int(message[1]), int(message[2])
        cmd = status & 0xF0
        is_note_on = cmd == 0x90 and velocity > 0
        is_note_off = cmd == 0x80 or (cmd == 0x90 and velocity == 0)
        if not (is_note_on or is_note_off):
            return

        kick = int(self.cfg.get("kick_note", 36))
        hihat = int(self.cfg.get("hihat_note", 44))
        pedal = "kick" if note == kick else "hihat" if note == hihat else None
        if pedal is None:
            return

        pressed = is_note_on
        self.mapper.handle_pedal(pedal, pressed)
        if self.logger:
            self.logger.log("midi_pedal", pedal=pedal, pressed=pressed, note=note, velocity=velocity)

    def stop(self) -> None:
        if self._midiin is not None:
            try:
                self._midiin.close_port()
            finally:
                self._midiin = None
            log.info("MIDI pedal reader stopped")
            if self.logger:
                self.logger.log("midi_stop")
