"""Readiness describes the database, not the load of this process."""

import asyncio
from collections.abc import AsyncIterator
from contextlib import asynccontextmanager

import httpx2
import pytest
from pydantic import SecretStr
from sqlalchemy import make_url, text
from sqlalchemy.ext.asyncio import AsyncEngine

from exampleservice.config import Settings
from exampleservice.lifecycle import Lifecycle
from exampleservice.main import create_app

_POOL_SIZE = 2


@asynccontextmanager
async def _database_proxy(url: str) -> AsyncIterator[tuple[str, asyncio.Server]]:
    """Forward to PostgreSQL. Closing the proxy looks like a dead database."""
    target = make_url(url)

    async def pump(reader: asyncio.StreamReader, writer: asyncio.StreamWriter) -> None:
        try:
            while data := await reader.read(65536):
                writer.write(data)
                await writer.drain()
        except ConnectionError:
            pass  # the test cut the connection
        finally:
            writer.close()

    async def forward(reader: asyncio.StreamReader, writer: asyncio.StreamWriter) -> None:
        upstream = await asyncio.open_connection(target.host, target.port)
        async with asyncio.TaskGroup() as pumps:
            pumps.create_task(pump(reader, upstream[1]))
            pumps.create_task(pump(upstream[0], writer))

    server = await asyncio.start_server(forward, "127.0.0.1", 0)
    port = server.sockets[0].getsockname()[1]
    address = target.set(host="127.0.0.1", port=port).render_as_string(hide_password=False)
    try:
        yield address, server
    finally:
        server.close()
        server.abort_clients()


async def _wait_for_blocked_statements(engine: AsyncEngine, count: int) -> None:
    waiting = text("SELECT count(*) FROM pg_locks WHERE NOT granted")
    async with asyncio.timeout(3), engine.connect() as connection:
        while await connection.scalar(waiting) != count:  # noqa: ASYNC110 -- locks send no event
            await asyncio.sleep(0.01)


@pytest.mark.integration
@pytest.mark.usefixtures("instrumentor")
@pytest.mark.asyncio
async def test_full_pool_stays_ready_and_dead_database_does_not(
    settings: Settings, engine: AsyncEngine, database_url: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setattr("exampleservice.telemetry.health._CACHE_SECONDS", 0.0)
    async with _database_proxy(database_url) as (address, proxy), asyncio.timeout(20):
        changes = {
            "auth_enabled": False,
            "database_url": SecretStr(address),
            "database_pool_size": _POOL_SIZE,
            "request_timeout_seconds": 10.0,
        }
        app = create_app(settings.model_copy(update=changes), Lifecycle())
        transport = httpx2.ASGITransport(app=app)
        async with (
            app.router.lifespan_context(app),
            httpx2.AsyncClient(transport=transport, base_url="http://service") as client,
            engine.begin() as blocker,
        ):
            await blocker.execute(text("LOCK TABLE orders IN ACCESS EXCLUSIVE MODE"))
            requests = [asyncio.create_task(client.get("/orders")) for _ in range(_POOL_SIZE)]
            await _wait_for_blocked_statements(engine, _POOL_SIZE)
            under_load = (await client.get("/readyz")).status_code

            proxy.close()
            proxy.abort_clients()
            requests.append(asyncio.create_task(client.get("/orders")))
            dead = [(await client.get(path)).status_code for path in ("/readyz", "/livez")]
            answers = [(await request).status_code for request in requests]

    assert (under_load, dead) == (200, [503, 200])
    assert answers == [503] * (_POOL_SIZE + 1)
