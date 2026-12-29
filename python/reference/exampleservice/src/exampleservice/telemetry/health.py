"""Bounded, briefly cached readiness."""

import asyncio
import logging
import time
from collections.abc import Awaitable, Callable, Mapping

from exampleservice.lifecycle import Lifecycle

_LOGGER = logging.getLogger(__name__)
_CHECK_TIMEOUT_SECONDS = 1.0
_CACHE_SECONDS = 1.0

type Check = Callable[[], Awaitable[None]]


class Readiness:
    """Combine the process state with the dependencies that every request needs."""

    def __init__(
        self,
        lifecycle: Lifecycle,
        checks: Mapping[str, Check],
        *,
        timeout_seconds: float = _CHECK_TIMEOUT_SECONDS,
        monotonic: Callable[[], float] = time.monotonic,
    ) -> None:
        self._lifecycle = lifecycle
        self._checks = checks
        self._timeout_seconds = timeout_seconds
        self._monotonic = monotonic
        self._lock = asyncio.Lock()
        self._checked_at: float | None = None
        self._healthy = False

    def is_alive(self) -> bool:
        """Report process viability. This looks at no dependency."""
        return self._lifecycle.is_alive()

    async def is_ready(self) -> bool:
        """Report whether this instance should receive traffic."""
        if not self._lifecycle.is_accepting():
            return False
        async with self._lock:
            now = self._monotonic()
            if self._checked_at is None or now - self._checked_at >= _CACHE_SECONDS:
                self._healthy = await self._run_checks()
                self._checked_at = now
        return self._healthy and self._lifecycle.is_accepting()

    async def _run_checks(self) -> bool:
        results = await asyncio.gather(*(self._passes(n, c) for n, c in self._checks.items()))
        return all(results)

    async def _passes(self, name: str, check: Check) -> bool:
        try:
            async with asyncio.timeout(self._timeout_seconds):
                await check()
        except Exception as error:
            _LOGGER.warning(
                "readiness check failed",
                extra={"dependency": name, "error_type": type(error).__name__},
            )
            return False
        return True
