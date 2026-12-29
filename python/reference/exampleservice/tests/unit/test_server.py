"""The platform shutdown order on a real socket."""

import asyncio
import logging
import os
import signal
import socket
from collections.abc import AsyncIterator
from contextlib import asynccontextmanager

import httpx2
import pytest
from fastapi import FastAPI
from starlette.middleware import Middleware

from exampleservice.api.http.health import build_health_router
from exampleservice.api.http.middleware import EnvelopeMiddleware
from exampleservice.config import Settings
from exampleservice.context import source
from exampleservice.lifecycle import Lifecycle
from exampleservice.server import build_server
from exampleservice.telemetry.health import Readiness


@pytest.mark.parametrize(
    ("trusted", "address"), [("127.0.0.0/8", "203.0.113.7"), ("192.0.2.1", "127.0.0.1")]
)
@pytest.mark.asyncio
async def test_forwarded_address_counts_only_from_a_trusted_proxy(
    settings: Settings, trusted: str, address: str
) -> None:
    @asynccontextmanager
    async def lifespan(_app: FastAPI) -> AsyncIterator[None]:
        yield

    app = FastAPI(lifespan=lifespan, middleware=[Middleware(EnvelopeMiddleware)])

    @app.get("/")
    async def seen() -> str | None:
        return source.get()

    changes = {"http_trusted_proxies": trusted, "shutdown_delay_seconds": 0}
    server = build_server(app, settings.model_copy(update=changes), Lifecycle())
    listener = socket.create_server(("127.0.0.1", 0))
    async with asyncio.timeout(10), asyncio.TaskGroup() as tasks:
        tasks.create_task(server.serve(sockets=[listener]))
        url = f"http://127.0.0.1:{listener.getsockname()[1]}/"
        async with httpx2.AsyncClient() as client:
            response = await client.get(url, headers={"X-Forwarded-For": "203.0.113.7"})
        server.should_exit = True

    assert response.json() == address


@pytest.mark.asyncio
async def test_sigterm_fails_readiness_first_and_loses_no_request(
    settings: Settings, caplog: pytest.LogCaptureFixture
) -> None:
    caplog.set_level(logging.INFO)
    events: list[str] = []
    entered, release = asyncio.Event(), asyncio.Event()
    lifecycle = Lifecycle()

    @asynccontextmanager
    async def lifespan(_app: FastAPI) -> AsyncIterator[None]:
        lifecycle.start()
        yield
        events.append("resources closed")

    app = FastAPI(lifespan=lifespan)
    app.include_router(build_health_router(Readiness(lifecycle, {})))

    @app.get("/slow")
    async def slow() -> str:
        entered.set()
        await release.wait()
        events.append("slow request finished")
        return "done"

    short = {"shutdown_delay_seconds": 1, "shutdown_work_seconds": 5}
    server = build_server(app, settings.model_copy(update=short), lifecycle)
    listener = socket.create_server(("127.0.0.1", 0))
    port = listener.getsockname()[1]
    previous = signal.signal(signal.SIGTERM, lambda *_: None)  # uvicorn re-raises at the end
    try:
        async with asyncio.timeout(10):  # a regression must fail, not hang
            serving = asyncio.create_task(server.serve(sockets=[listener]))
            async with httpx2.AsyncClient(base_url=f"http://127.0.0.1:{port}") as client:
                in_flight = asyncio.create_task(client.get("/slow"))
                await entered.wait()
                assert (await client.get("/readyz")).status_code == 200

                os.kill(os.getpid(), signal.SIGTERM)
                await lifecycle.draining.wait()
                during_delay = [
                    (await client.get(path)).status_code for path in ("/readyz", "/livez")
                ]
                release.set()
                assert (await in_flight).status_code == 200
            await serving
    finally:
        signal.signal(signal.SIGTERM, previous)

    assert during_delay == [503, 200]
    assert "uvicorn.access" not in {record.name for record in caplog.records}
    assert not logging.getLogger("uvicorn").handlers
    assert events == ["slow request finished", "resources closed"]
