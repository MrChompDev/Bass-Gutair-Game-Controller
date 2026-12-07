from __future__ import annotations

import asyncio
import json
import logging
import threading
from typing import Any

from .states import MascotState

log = logging.getLogger(__name__)


class MascotBridge:
    """WebSocket broadcast of hub events to mascot host (PTube/Flood Tuber/adapter)."""

    def __init__(self, config: dict[str, Any], logger=None) -> None:
        self.cfg = config
        self.logger = logger
        self.clients: set[Any] = set()
        self._loop: asyncio.AbstractEventLoop | None = None
        self._thread = threading.Thread(target=self._run, name="mascot-ws", daemon=True)
        self._server = None
        self._ready = threading.Event()
        self._stopping = threading.Event()

    def start(self) -> None:
        if not self.cfg.get("enabled", True):
            return
        if self._thread.is_alive():
            return
        self._thread.start()
        self._ready.wait(timeout=2.0)

    def stop(self) -> None:
        self._stopping.set()
        if not self._loop:
            return

        async def _shutdown():
            if self._server is not None:
                self._server.close()
                await self._server.wait_closed()
            for ws in list(self.clients):
                try:
                    await ws.close()
                except Exception:
                    pass
            self.clients.clear()
            self._loop.stop()

        try:
            fut = asyncio.run_coroutine_threadsafe(_shutdown(), self._loop)
            fut.result(timeout=2.0)
        except Exception:
            try:
                self._loop.call_soon_threadsafe(self._loop.stop)
            except Exception:
                pass
        if self._thread.is_alive():
            self._thread.join(timeout=2.0)

    def _run(self) -> None:
        self._loop = asyncio.new_event_loop()
        asyncio.set_event_loop(self._loop)
        try:
            self._loop.run_until_complete(self._serve())
            self._ready.set()
            self._loop.run_forever()
        finally:
            pending = asyncio.all_tasks(self._loop)
            for task in pending:
                task.cancel()
            try:
                self._loop.run_until_complete(asyncio.gather(*pending, return_exceptions=True))
            except Exception:
                pass
            self._loop.close()

    async def _serve(self) -> None:
        try:
            import websockets  # type: ignore
        except Exception as e:  # pragma: no cover
            raise RuntimeError("websockets dependency is required for mascot bridge") from e

        host = self.cfg.get("ws_host", "127.0.0.1")
        port = int(self.cfg.get("ws_port", 8765))
        self._server = await websockets.serve(self._handler, host, port)
        log.info("Mascot bridge listening on ws://%s:%s", host, port)
        if self.logger:
            self.logger.log("mascot_ws_start", host=host, port=port)

    async def _handler(self, websocket):
        self.clients.add(websocket)
        try:
            await websocket.wait_closed()
        finally:
            self.clients.discard(websocket)

    def publish(self, message: dict[str, Any]) -> None:
        if not self._loop or self._stopping.is_set() or not self.clients:
            return
        data = json.dumps(message, ensure_ascii=False)
        try:
            asyncio.run_coroutine_threadsafe(self._broadcast(data), self._loop)
        except Exception:
            pass

    async def _broadcast(self, data: str) -> None:
        stale = []
        for ws in list(self.clients):
            try:
                await ws.send(data)
            except Exception:
                stale.append(ws)
        for ws in stale:
            self.clients.discard(ws)

    def publish_from_hub_event(self, evt: Any) -> None:
        # Minimal mapping: action-zone pluck -> excited pulse; note off -> neutral.
        # Extend with game hooks/manual triggers during production.
        note = getattr(evt, "note", None)
        onset = bool(getattr(evt, "onset", False))
        off = bool(getattr(evt, "off", False))
        if onset and note:
            self.publish({
                "type": "mascot",
                "state": MascotState.EXCITED.value,
                "source": "note_on",
                "note": note,
            })
        elif off and note:
            self.publish({
                "type": "mascot",
                "state": MascotState.NEUTRAL.value,
                "source": "note_off",
                "note": note,
            })
