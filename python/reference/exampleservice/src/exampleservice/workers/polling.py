"""A supervised polling loop.

One pass is one unit of work: one batch, or one claimed item. A failed or hung pass
is logged and counted, and the loop goes on without a limit. After a failure the loop
checks the dependency once, because the error class alone does not tell an outage from
a defect. Only a stop request ends it.
"""

import asyncio
import contextlib
import logging
import random
from collections.abc import Awaitable, Callable, Collection
from dataclasses import dataclass

from opentelemetry.metrics import MeterProvider

_LOGGER = logging.getLogger(__name__)
_MAX_BACKOFF_SECONDS = 60.0
_CHECK_TIMEOUT_SECONDS = 5.0


@dataclass(frozen=True, slots=True)
class Schedule:
    """Time limits of one worker."""

    interval_seconds: float
    pass_timeout_seconds: float


class PollingWorker:
    """Run `run_once` until the stop event is set.

    `run_once` returns True when more work is waiting. `check` raises when the
    dependency of every pass is unreachable.
    """

    def __init__(
        self,
        name: str,
        run_once: Callable[[], Awaitable[bool]],
        check: Callable[[], Awaitable[None]],
        schedule: Schedule,
        meter_provider: MeterProvider,
        *,
        uniform: Callable[[float, float], float] = random.uniform,
    ) -> None:
        self.name = name
        self._run_once = run_once
        self._check = check
        self._schedule = schedule
        self._uniform = uniform
        self._passes = meter_provider.get_meter(__name__).create_counter(
            "worker.pass.count", unit="{pass}", description="Finished worker passes."
        )

    async def run(self, stop: asyncio.Event) -> None:
        """Work until `stop` is set. The pass in progress finishes first."""
        failures = 0
        while not stop.is_set():
            try:
                async with asyncio.timeout(self._schedule.pass_timeout_seconds):
                    has_more = await self._run_once()
            except Exception as error:
                failures += 1
                await self._report(error)
                await _wait(stop, self._backoff_seconds(failures))
            else:
                failures = 0
                self._count("success")
                await _wait(stop, 0.0 if has_more else self._interval_seconds())

    async def _report(self, error: Exception) -> None:
        if await self._dependency_answers():
            self._count("failure")
            _LOGGER.error("worker pass failed", exc_info=error, extra={"worker": self.name})
        else:
            self._count("outage")
            _LOGGER.warning("worker waits for its dependency", extra={"worker": self.name})

    async def _dependency_answers(self) -> bool:
        try:
            async with asyncio.timeout(_CHECK_TIMEOUT_SECONDS):
                await self._check()
        except Exception:  # every failure means the same thing here
            return False
        return True

    def _interval_seconds(self) -> float:
        interval = self._schedule.interval_seconds
        return self._uniform(0.9 * interval, 1.1 * interval)  # replicas must not run together

    def _backoff_seconds(self, failures: int) -> float:
        ceiling = min(_MAX_BACKOFF_SECONDS, 2.0 ** min(failures, 10))
        return self._uniform(0.0, ceiling)

    def _count(self, outcome: str) -> None:
        self._passes.add(1, {"worker": self.name, "outcome": outcome})


async def _wait(stop: asyncio.Event, seconds: float) -> None:
    if seconds == 0.0:
        await asyncio.sleep(0)  # let other tasks run between full batches
        return
    with contextlib.suppress(TimeoutError):
        async with asyncio.timeout(seconds):
            await stop.wait()


async def finish_within(tasks: Collection[asyncio.Task[None]], seconds: float) -> None:
    """Wait for stopping workers, then cancel them. Never wait without a limit."""
    _, pending = await asyncio.wait(tasks, timeout=seconds)
    for late in pending:
        _LOGGER.warning("worker cancelled at shutdown", extra={"worker": late.get_name()})
        late.cancel()
