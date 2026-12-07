from __future__ import annotations

import logging
import queue
import time
from dataclasses import dataclass
from typing import Any

log = logging.getLogger(__name__)


@dataclass(slots=True)
class NoteEvent:
    note: str          # e.g. "F#1"
    midi: int
    confidence: float
    velocity: float
    t_capture: float   # perf_counter timestamp near capture/callback
    t_detect: float    # perf_counter timestamp after detection
    onset: bool
    off: bool = False


class _NumpyPitchFallback:
    """Simple monophonic pitch detector using autocorrelation.

    Fallback for environments where aubio is unavailable (e.g. Python 3.13 build issues).
    Not as robust as aubio YIN, but good enough for clean bass input in G0/G1.
    """

    def __init__(self, sample_rate: int, hop_size: int, silence_db: float = -45.0) -> None:
        import numpy as np

        self.np = np
        self.sample_rate = sample_rate
        self.hop_size = hop_size
        self.buf_size = hop_size * 4
        self.silence_db = silence_db
        self._buf = np.zeros(self.buf_size, dtype=np.float32)

    def set_silence(self, silence_db: float) -> None:
        self.silence_db = float(silence_db)

    def _rms_db(self, x) -> float:
        np = self.np
        rms = float(np.sqrt(np.mean(np.square(x), dtype=np.float32) + 1e-12))
        return 20.0 * float(np.log10(rms + 1e-12))

    def detect(self, chunk) -> tuple[float, float]:
        np = self.np
        # Rolling buffer for stable low-note detection.
        self._buf = np.roll(self._buf, -len(chunk))
        self._buf[-len(chunk) :] = chunk
        x = self._buf.astype(np.float32, copy=False)

        if self._rms_db(x) < self.silence_db:
            return 0.0, 0.0

        x = x - float(np.mean(x))
        corr = np.correlate(x, x, mode="full")
        corr = corr[len(corr) // 2 :]
        if corr.size < 3 or corr[0] <= 1e-9:
            return 0.0, 0.0
        corr = corr / corr[0]

        # Bass range: ~E1 (41Hz) to ~G4 (392Hz) with margin.
        min_lag = max(1, int(self.sample_rate / 450))
        max_lag = min(len(corr) - 2, int(self.sample_rate / 35))
        if max_lag <= min_lag:
            return 0.0, 0.0

        region = corr[min_lag:max_lag]
        peak_idx = int(np.argmax(region)) + min_lag
        peak = float(corr[peak_idx])
        if peak < 0.25:
            return 0.0, 0.0

        # Parabolic interpolation around peak.
        left, center, right = (
            float(corr[peak_idx - 1]),
            float(corr[peak_idx]),
            float(corr[peak_idx + 1]),
        )
        denom = left - 2 * center + right
        shift = 0.0 if abs(denom) < 1e-12 else 0.5 * (left - right) / denom
        lag = peak_idx + shift
        if lag <= 0:
            return 0.0, 0.0

        freq = float(self.sample_rate / lag)
        if freq <= 0:
            return 0.0, 0.0
        midi = 69.0 + 12.0 * float(np.log2(freq / 440.0))
        conf = max(0.0, min(1.0, peak))
        return midi, conf


class PitchDetector:
    """Monophonic pitch detection. Feeds NoteEvent into a thread-safe queue.

    HOT PATH: called from audio callback. Avoid allocations/logging/blocking.
    """

    NOTE_NAMES = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]

    def __init__(self, config: dict[str, Any], events: queue.Queue, logger=None) -> None:
        self.cfg = config
        self.events = events
        self.logger = logger
        self.sample_rate = int(config.get("sample_rate", 48000))
        self.hop_size = int(config.get("hop_size", 256))
        self.min_conf = float(config.get("min_confidence", 0.8))
        self.silence_db = float(config.get("silence_db", -45))
        self.method = str(config.get("method", "yin"))
        self._detector: Any = None
        self._backend = "none"
        self._last_note: str | None = None
        self._np = None

    def configure(self, sample_rate: int, hop_size: int) -> None:
        self.sample_rate = int(sample_rate)
        self.hop_size = int(hop_size)
        self._last_note = None

        # Preferred backend: aubio
        try:
            import aubio  # type: ignore
            import numpy as np  # type: ignore

            self._np = np
            buf_size = self.hop_size * 4
            det = aubio.pitch(self.method, buf_size, self.hop_size, self.sample_rate)
            det.set_unit("midi")
            det.set_silence(self.silence_db)
            self._detector = det
            self._backend = "aubio"
            if self.logger:
                self.logger.log("pitch_backend", backend="aubio", method=self.method)
            return
        except Exception as e:
            log.warning("aubio unavailable, falling back to numpy pitch detector: %s", e)
            if self.logger:
                self.logger.log("pitch_backend_fallback", error=str(e))

        # Fallback backend: numpy autocorrelation
        try:
            import numpy as np  # type: ignore

            self._np = np
            self._detector = _NumpyPitchFallback(
                sample_rate=self.sample_rate,
                hop_size=self.hop_size,
                silence_db=self.silence_db,
            )
            self._backend = "numpy"
            if self.logger:
                self.logger.log("pitch_backend", backend="numpy")
        except Exception as e:  # pragma: no cover
            raise RuntimeError(
                "No pitch backend available. Install aubio, or at least numpy for fallback."
            ) from e

    @classmethod
    def midi_to_note(cls, midi: int) -> str:
        name = cls.NOTE_NAMES[midi % 12]
        octave = (midi // 12) - 1
        return f"{name}{octave}"

    def process_block(self, samples: Any, time_info: Any = None) -> None:
        if self._detector is None:
            self.configure(self.sample_rate, self.hop_size)

        _ = time_info
        np = self._np
        det = self._detector
        if np is None or det is None:
            return

        t_capture = time.perf_counter()
        buf = samples
        if not isinstance(buf, np.ndarray) or buf.dtype != np.float32 or not buf.flags["C_CONTIGUOUS"]:
            buf = np.ascontiguousarray(samples, dtype=np.float32)

        hop = self.hop_size
        for i in range(0, len(buf) - hop + 1, hop):
            chunk = buf[i : i + hop]
            midi_f, conf = self._detect(chunk, det)
            if conf < self.min_conf or midi_f <= 0:
                if self._last_note is not None:
                    self._emit_off(t_capture)
                continue

            midi_i = int(round(midi_f))
            note = self.midi_to_note(midi_i)
            onset = note != self._last_note
            self._last_note = note
            evt = NoteEvent(
                note=note,
                midi=midi_i,
                confidence=conf,
                velocity=min(1.0, max(0.0, conf)),
                t_capture=t_capture,
                t_detect=time.perf_counter(),
                onset=onset,
                off=False,
            )
            self._try_put(evt)

    def _detect(self, chunk, det) -> tuple[float, float]:
        if self._backend == "aubio":
            midi_f = float(det(chunk)[0])
            conf = float(det.get_confidence())
            return midi_f, conf
        # numpy fallback
        return det.detect(chunk)

    def _emit_off(self, t_capture: float) -> None:
        note = self._last_note
        if note is None:
            return
        self._last_note = None
        evt = NoteEvent(
            note=note,
            midi=-1,
            confidence=0.0,
            velocity=0.0,
            t_capture=t_capture,
            t_detect=time.perf_counter(),
            onset=False,
            off=True,
        )
        self._try_put(evt)

    def _try_put(self, evt: NoteEvent) -> None:
        try:
            self.events.put_nowait(evt)
        except queue.Full:
            pass
