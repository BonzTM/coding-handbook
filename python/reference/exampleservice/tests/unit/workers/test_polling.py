"""The loop survives bad work and stops inside its budget."""

import asyncio
import logging
from collections.abc import Awaitable, Callable

import pytest
from opentelemetry.sdk.metrics import MeterProvider
from opentelemetry.sdk.metrics.export import InMemoryMetricReader, MetricsData, NumberDataPoint

from exampleservice.core.errors import DependencyUnavailableError
from exampleservice.lifecycle import Lifecycle
from exampleservice.main import supervise
from exampleservice.workers import polling
from exampleservice.workers.polling import PollingWorker, Schedule, finish_within


async def _available() -> None:
    """Answer, as a dependency that works."""


def _worker(
    run_once: Callable[[], Awaitable[bool]],
    *,
    pass_timeout: float = 5.0,
    check: Callable[[], Awaitable[None]] = _available,
    reader: InMemoryMetricReader | None = None,
) -> PollingWorker:
    meters = MeterProvider([reader] if reader else [])
    schedule = Schedule(interval_seconds=0.001, pass_timeout_seconds=pass_timeout)
    return PollingWorker(
        "test", run_once, check, schedule, meters, uniform=lambda _low, _high: 0.001
    )


def _worker_records(caplog: pytest.LogCaptureFixture) -> list[logging.LogRecord]:
    """Skip other loggers. An abandoned exporter thread of another test can log at any time."""
    return [record for record in caplog.records if record.name == polling.__name__]


async def _run(worker: PollingWorker, stop: asyncio.Event) -> None:
    async with asyncio.timeout(5):  # a loop that ignores `stop` must fail, not run on
        await worker.run(stop)


@pytest.mark.asyncio
async def test_failed_pass_is_counted_and_the_next_one_runs() -> None:
    stop, reader, passes = asyncio.Event(), InMemoryMetricReader(), 0

    async def run_once() -> bool:
        nonlocal passes
        passes += 1
        if passes == 1:
            raise ValueError("poison")
        stop.set()
        return False

    await _run(_worker(run_once, reader=reader), stop)

    data = reader.get_metrics_data()
    assert isinstance(data, MetricsData)
    points = data.resource_metrics[0].scope_metrics[0].metrics[0].data.data_points
    counts = {
        (point.attributes or {})["outcome"]: point.value
        for point in points
        if isinstance(point, NumberDataPoint)
    }
    assert counts == {"failure": 1, "success": 1}


@pytest.mark.asyncio
async def test_outage_is_waited_out_and_logged_without_a_stack(
    caplog: pytest.LogCaptureFixture,
) -> None:
    stop, passes = asyncio.Event(), 0

    async def run_once() -> bool:
        nonlocal passes
        passes += 1
        if passes < 50:  # far more than any retry limit for one message
            raise DependencyUnavailableError("database")
        stop.set()
        return False

    async def refuse() -> None:
        raise DependencyUnavailableError("database")

    await _run(_worker(run_once, check=refuse), stop)

    assert passes == 50
    assert {(record.message, record.exc_info) for record in _worker_records(caplog)} == {
        ("worker waits for its dependency", None)
    }


@pytest.mark.asyncio
async def test_storage_error_while_the_dependency_answers_is_a_failure(
    caplog: pytest.LogCaptureFixture,
) -> None:
    stop = asyncio.Event()

    async def run_once() -> bool:
        stop.set()
        raise DependencyUnavailableError("database")  # for example a statement timeout

    await _run(_worker(run_once), stop)

    (record,) = _worker_records(caplog)
    assert (record.message, record.exc_info is None) == ("worker pass failed", False)


@pytest.mark.asyncio
async def test_hung_pass_times_out_and_the_next_one_runs() -> None:
    stop, never, passes = asyncio.Event(), asyncio.Event(), 0

    async def run_once() -> bool:
        nonlocal passes
        passes += 1
        if passes == 1:
            await never.wait()
        stop.set()
        return False

    await _run(_worker(run_once, pass_timeout=0.01), stop)

    assert passes == 2


@pytest.mark.asyncio
async def test_no_pass_count_ends_a_healthy_worker() -> None:
    stop, passes = asyncio.Event(), 0

    async def run_once() -> bool:
        nonlocal passes
        passes += 1
        if passes == 10_000:
            stop.set()
        return True

    await _run(_worker(run_once), stop)

    assert passes == 10_000


@pytest.mark.asyncio
async def test_stop_lets_the_pass_in_progress_finish() -> None:
    stop, entered, release = asyncio.Event(), asyncio.Event(), asyncio.Event()
    finished = False

    async def run_once() -> bool:
        nonlocal finished
        entered.set()
        await release.wait()
        finished = True
        return True

    task = asyncio.create_task(_run(_worker(run_once), stop))
    await entered.wait()
    stop.set()
    release.set()
    await finish_within([task], 5.0)

    assert finished
    assert not task.cancelled()


@pytest.mark.asyncio
async def test_stuck_pass_is_cancelled_when_the_budget_ends() -> None:
    stop, entered, never = asyncio.Event(), asyncio.Event(), asyncio.Event()

    async def run_once() -> bool:
        entered.set()
        await never.wait()
        return False

    task = asyncio.create_task(_run(_worker(run_once), stop))
    await entered.wait()
    stop.set()
    async with asyncio.timeout(5):
        await finish_within([task], 0.01)

    with pytest.raises(asyncio.CancelledError):
        await task


@pytest.mark.asyncio
async def test_dead_loop_fails_liveness(monkeypatch: pytest.MonkeyPatch) -> None:
    async def run_once() -> bool:
        return False

    async def die(_stop: asyncio.Event) -> None:
        raise RuntimeError("bug in the loop")

    lifecycle, worker = Lifecycle(), _worker(run_once)
    lifecycle.start()
    monkeypatch.setattr(worker, "run", die)

    await supervise(worker, lifecycle)

    assert not lifecycle.is_alive()
    assert not lifecycle.is_accepting()
