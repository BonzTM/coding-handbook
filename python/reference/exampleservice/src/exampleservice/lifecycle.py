"""Process state that probes, the server and workers share."""

import asyncio
import time


class Lifecycle:
    """Track startup, drain and fatal worker failure for one process."""

    def __init__(self) -> None:
        self.draining = asyncio.Event()
        self._drain_began_at = 0.0
        self._started = False
        self._failed = False

    def start(self) -> None:
        """Record that startup is complete."""
        self._started = True

    def begin_drain(self) -> None:
        """Turn readiness off and tell workers to take no new work."""
        if not self.draining.is_set():
            self._drain_began_at = time.monotonic()
            self.draining.set()

    def seconds_draining(self) -> float:
        """Return the time since the drain began."""
        return time.monotonic() - self._drain_began_at if self.draining.is_set() else 0.0

    def fail(self) -> None:
        """Record that an owned task died, so that liveness asks for a restart."""
        self._failed = True

    def is_accepting(self) -> bool:
        """Report whether new work is welcome."""
        return self._started and not self._failed and not self.draining.is_set()

    def is_alive(self) -> bool:
        """Report whether the process can still do its job."""
        return not self._failed
