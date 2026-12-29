"""Calls, duration and retries of one dependency."""

import time
from collections.abc import Iterator
from contextlib import contextmanager

from opentelemetry.metrics import MeterProvider


class DependencyMetrics:
    """Measure logical calls. The HTTP instrumentation measures each attempt."""

    def __init__(self, meter_provider: MeterProvider, dependency: str) -> None:
        self._dependency = dependency
        meter = meter_provider.get_meter(__name__)
        self._duration = meter.create_histogram(
            "dependency.call.duration",
            unit="s",
            description="Logical calls, with the wait for a slot and every retry.",
        )
        self._retries = meter.create_counter(
            "dependency.call.retries", unit="{retry}", description="Attempts after the first one."
        )

    @contextmanager
    def measure(self) -> Iterator[None]:
        """Record one call. Its histogram count is the number of calls."""
        started, outcome = time.perf_counter(), "failure"
        try:
            yield
            outcome = "success"
        finally:
            attributes = {"dependency": self._dependency, "outcome": outcome}
            self._duration.record(time.perf_counter() - started, attributes)

    def count_retry(self) -> None:
        """Record one attempt after the first."""
        self._retries.add(1, {"dependency": self._dependency})
