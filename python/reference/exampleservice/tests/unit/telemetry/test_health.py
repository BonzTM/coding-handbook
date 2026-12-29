"""Bounded and cached readiness."""

import asyncio

import pytest

from exampleservice.lifecycle import Lifecycle
from exampleservice.telemetry.health import Readiness


class Dependency:
    """Check with a controllable result."""

    def __init__(self) -> None:
        self.calls = 0
        self.is_down = False

    async def check(self) -> None:
        self.calls += 1
        if self.is_down:
            raise ConnectionError


@pytest.mark.asyncio
async def test_readiness_follows_startup_dependency_and_cache() -> None:
    now, lifecycle, dependency = [0.0], Lifecycle(), Dependency()
    readiness = Readiness(lifecycle, {"db": dependency.check}, monotonic=lambda: now[0])

    assert not await readiness.is_ready()
    lifecycle.start()
    assert await readiness.is_ready()

    dependency.is_down = True
    assert await readiness.is_ready()  # cached
    now[0] = 1.0
    assert not await readiness.is_ready()
    assert readiness.is_alive()
    assert dependency.calls == 2


@pytest.mark.asyncio
async def test_hung_dependency_is_not_ready() -> None:
    lifecycle, never = Lifecycle(), asyncio.Event()
    lifecycle.start()

    async def hang() -> None:
        await never.wait()

    assert not await Readiness(lifecycle, {"db": hang}, timeout_seconds=0.01).is_ready()
