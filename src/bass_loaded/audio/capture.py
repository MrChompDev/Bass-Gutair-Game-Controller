from __future__ import annotations

import logging
from typing import Any

from bass_loaded.audio.pitch import PitchDetector

log = logging.getLogger(__name__)


class AudioCapture:
    """Owns the sounddevice input stream.

    HOT PATH: audio callback must stay allocation-light and never touch UI/logging.
    """

    def __init__(self, config: dict[str, Any], pitch: PitchDetector, logger=None) -> None:
        self.cfg = config
        self.pitch = pitch
        self.logger = logger
        self.stream: Any = None

    def _callback(self, indata, frames, time_info, status) -> None:
        # HOT PATH: no GUI, no blocking, no heavy logging.
        _ = frames, status
        self.pitch.process_block(indata[:, 0], time_info)

    def start(self) -> None:
        try:
            import sounddevice as sd  # type: ignore
        except Exception as e:  # pragma: no cover - environment dependent
            raise RuntimeError(
                "sounddevice/PortAudio are required for audio capture. Install project dependencies."
            ) from e

        sample_rate = int(self.cfg.get("sample_rate", 48000))
        blocksize = int(self.cfg.get("blocksize", 512))
        hop_size = int(self.cfg.get("hop_size", 256))
        channels = int(self.cfg.get("channels", 1))

        self.pitch.configure(sample_rate=sample_rate, hop_size=hop_size)

        self.stream = sd.InputStream(
            device=self.cfg.get("device"),
            samplerate=sample_rate,
            blocksize=blocksize,
            channels=channels,
            dtype="float32",
            latency=self.cfg.get("latency", "low"),
            callback=self._callback,
        )
        self.stream.start()
        msg = {
            "device": self.cfg.get("device"),
            "sample_rate": sample_rate,
            "blocksize": blocksize,
            "hop_size": hop_size,
        }
        log.info("Audio capture started: %s", msg)
        if self.logger:
            self.logger.log("audio_start", **msg)

    def stop(self) -> None:
        if self.stream is not None:
            try:
                self.stream.stop()
                self.stream.close()
            finally:
                self.stream = None
            log.info("Audio capture stopped")
            if self.logger:
                self.logger.log("audio_stop")
