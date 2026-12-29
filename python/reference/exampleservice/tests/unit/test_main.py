"""The assembled application without its dependencies."""

import asyncio

import httpx2
import pytest

from exampleservice.config import Settings
from exampleservice.lifecycle import Lifecycle
from exampleservice.main import create_app


@pytest.mark.parametrize("auth_enabled", [True, False])
@pytest.mark.asyncio
async def test_service_starts_and_stops_while_every_dependency_is_down(
    settings: Settings, auth_enabled: bool
) -> None:
    unreachable = {
        "auth_enabled": auth_enabled,
        "auth_issuer": "http://127.0.0.1:1",
        "shutdown_close_seconds": 1,
    }
    lifecycle = Lifecycle()
    app = create_app(settings.model_copy(update=unreachable), lifecycle)

    async with (
        app.router.lifespan_context(app),
        httpx2.AsyncClient(
            transport=httpx2.ASGITransport(app=app), base_url="http://service"
        ) as client,
    ):
        workers = {"idempotency-retention"} | ({"signing-key-refresh"} if auth_enabled else set())
        assert workers <= {task.get_name() for task in asyncio.all_tasks()}
        assert (await client.get("/livez")).status_code == 200
        assert (await client.get("/readyz")).status_code == 503

    assert lifecycle.draining.is_set()
