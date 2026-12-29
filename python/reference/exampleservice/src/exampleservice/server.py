"""Uvicorn wiring for the platform shutdown order."""

import socket
from typing import override

import uvicorn
from fastapi import FastAPI

from exampleservice.config import Settings
from exampleservice.lifecycle import Lifecycle


class DrainingServer(uvicorn.Server):
    """Fail readiness before the drain delay, while the listener still accepts."""

    def __init__(self, config: uvicorn.Config, lifecycle: Lifecycle) -> None:
        super().__init__(config)
        self._lifecycle = lifecycle

    @override
    async def shutdown(self, sockets: list[socket.socket] | None = None) -> None:
        """Announce the drain, then let Uvicorn drain, close and stop lifespan."""
        self._lifecycle.begin_drain()
        await super().shutdown(sockets)


def build_server(app: FastAPI, settings: Settings, lifecycle: Lifecycle) -> DrainingServer:
    """Create the server. Our own middleware writes the access log."""
    config = uvicorn.Config(
        app,
        host=settings.http_host,
        port=settings.http_port,
        lifespan="on",
        log_config=None,
        access_log=False,
        server_header=False,
        forwarded_allow_ips=settings.http_trusted_proxies,
        timeout_keep_alive=settings.http_keep_alive_seconds,
        timeout_lame_duck=settings.shutdown_delay_seconds,
        timeout_graceful_shutdown=settings.shutdown_work_seconds,
    )
    return DrainingServer(config, lifecycle)
