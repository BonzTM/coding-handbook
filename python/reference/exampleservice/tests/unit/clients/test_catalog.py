"""Catalog retries, budgets and parsing, without real time."""

import asyncio
import logging
import time
from collections.abc import Callable, Sequence

import httpx2
import pytest
from opentelemetry.sdk.metrics import MeterProvider
from opentelemetry.sdk.metrics.export import (
    HistogramDataPoint,
    InMemoryMetricReader,
    MetricsData,
    NumberDataPoint,
)

from exampleservice.clients.catalog import CatalogClient, CatalogLimits
from exampleservice.clients.metrics import DependencyMetrics
from exampleservice.core.errors import DependencyUnavailableError
from exampleservice.core.models import Money, Sku
from exampleservice.telemetry.logging import JsonFormatter

_PRICE = {"amountMinor": 1999, "currency": "USD", "added": "later"}
type Handler = Callable[[httpx2.Request], httpx2.Response]


class FakeTime:
    """Monotonic time that only sleeping moves."""

    def __init__(self) -> None:
        self.now = 100.0
        self.sleeps: list[float] = []

    async def sleep(self, seconds: float) -> None:
        self.sleeps.append(seconds)
        self.now += seconds


def _client(
    handler: Handler,
    time: FakeTime,
    *,
    reader: InMemoryMetricReader | None = None,
    **limits: float,
) -> CatalogClient:
    transport = httpx2.MockTransport(handler)
    return CatalogClient(
        httpx2.AsyncClient(base_url="https://catalog.example.com", transport=transport),
        CatalogLimits(
            max_attempts=3,
            total_timeout_seconds=limits.get("total", 9.0),
            concurrency=int(limits.get("concurrency", 8)),
        ),
        DependencyMetrics(MeterProvider([reader] if reader else []), "catalog"),
        sleep=time.sleep,
        monotonic=lambda: time.now,
        uniform=lambda _low, high: high,
    )


def _sequence(responses: Sequence[httpx2.Response | Exception]) -> tuple[Handler, list[str]]:
    seen: list[str] = []

    def handler(request: httpx2.Request) -> httpx2.Response:
        response = responses[len(seen)]
        seen.append(request.url.path)
        if isinstance(response, Exception):
            raise response
        return response

    return handler, seen


@pytest.mark.asyncio
async def test_transient_failures_are_retried_with_growing_backoff() -> None:
    handler, seen = _sequence(
        [httpx2.Response(503), httpx2.ReadTimeout("slow"), httpx2.Response(200, json=_PRICE)]
    )
    time = FakeTime()

    price = await _client(handler, time).price_for(Sku("sku-1"))

    assert price == Money(1999, "USD")
    assert seen == ["/v1/catalog/sku-1"] * 3
    assert time.sleeps == [0.1, 0.2]


@pytest.mark.parametrize("last", [httpx2.Response(503), httpx2.ConnectError("down")])
@pytest.mark.asyncio
async def test_attempts_are_bounded(last: httpx2.Response | Exception) -> None:
    handler, seen = _sequence([httpx2.Response(503), httpx2.Response(503), last])

    with pytest.raises(DependencyUnavailableError):
        await _client(handler, FakeTime()).price_for(Sku("sku-1"))

    assert len(seen) == 3


@pytest.mark.parametrize(
    "response",
    [
        httpx2.Response(400),
        httpx2.Response(500),
        httpx2.Response(200, content=b"{"),
        httpx2.Response(200, json={"amountMinor": -1, "currency": "USD"}),
        httpx2.Response(200, content=b"a" * (64 * 1024 + 1)),
    ],
)
@pytest.mark.asyncio
async def test_permanent_failures_use_one_attempt(response: httpx2.Response) -> None:
    handler, seen = _sequence([response])

    with pytest.raises(DependencyUnavailableError):
        await _client(handler, FakeTime()).price_for(Sku("sku-1"))

    assert len(seen) == 1


@pytest.mark.asyncio
async def test_calls_and_retries_are_counted_by_outcome() -> None:
    responses = [httpx2.Response(503), httpx2.Response(200, json=_PRICE), httpx2.Response(400)]
    handler, _ = _sequence(responses)
    reader = InMemoryMetricReader()
    client = _client(handler, FakeTime(), reader=reader)

    await client.price_for(Sku("sku-1"))
    with pytest.raises(DependencyUnavailableError):
        await client.price_for(Sku("sku-1"))

    data = reader.get_metrics_data()
    assert isinstance(data, MetricsData)
    counts = {
        (metric.name, (point.attributes or {}).get("outcome")): (
            point.count if isinstance(point, HistogramDataPoint) else point.value
        )
        for metric in data.resource_metrics[0].scope_metrics[0].metrics
        for point in metric.data.data_points
        if isinstance(point, HistogramDataPoint | NumberDataPoint)
    }
    assert counts == {
        ("dependency.call.duration", "success"): 1,
        ("dependency.call.duration", "failure"): 1,
        ("dependency.call.retries", None): 1,
    }


@pytest.mark.asyncio
async def test_retry_after_is_honored_only_inside_the_budget() -> None:
    limited = httpx2.Response(429, headers={"Retry-After": "4"})
    handler, seen = _sequence([limited, limited, limited])
    time = FakeTime()

    with pytest.raises(DependencyUnavailableError):
        await _client(handler, time, total=7.0).price_for(Sku("sku-1"))

    assert time.sleeps == [4.0]
    assert len(seen) == 2


@pytest.mark.asyncio
async def test_retry_after_past_the_deadline_ends_the_call_at_once() -> None:
    handler, seen = _sequence([httpx2.Response(503, headers={"Retry-After": "9"})])
    time = FakeTime()

    with pytest.raises(DependencyUnavailableError):
        await _client(handler, time, total=9.0).price_for(Sku("sku-1"))

    assert (time.sleeps, len(seen)) == ([], 1)


@pytest.mark.asyncio
async def test_total_budget_covers_the_wait_for_admission() -> None:
    entered, never = asyncio.Event(), asyncio.Event()

    async def hang(_request: httpx2.Request) -> httpx2.Response:
        entered.set()
        await never.wait()
        raise AssertionError

    client = CatalogClient(
        httpx2.AsyncClient(base_url="https://c.example.com", transport=httpx2.MockTransport(hang)),
        CatalogLimits(max_attempts=1, total_timeout_seconds=0.2, concurrency=1),
        DependencyMetrics(MeterProvider(), "catalog"),
    )
    started = time.monotonic()
    results = await asyncio.gather(
        *(client.price_for(Sku("sku-1")) for _ in range(5)), return_exceptions=True
    )

    assert entered.is_set()
    assert [type(result) for result in results] == [DependencyUnavailableError] * 5
    # One total is 0.2 s. A wait outside the total would add up to 1 s.
    assert time.monotonic() - started < 0.6


@pytest.mark.parametrize(
    "response",
    [
        httpx2.Response(200, json={"amountMinor": "jane@example.org", "currency": "USD"}),
        httpx2.Response(400, json={"echo": "jane@example.org"}),
    ],
)
@pytest.mark.asyncio
async def test_failure_puts_no_response_value_into_a_log_record(response: httpx2.Response) -> None:
    handler, _ = _sequence([response])
    with pytest.raises(DependencyUnavailableError) as failure:
        await _client(handler, FakeTime()).price_for(Sku("sku-1"))

    record = logging.makeLogRecord({"exc_info": (type(failure.value), failure.value, None)})
    line = JsonFormatter("orders", "test").format(record)

    assert "DependencyUnavailableError" in line
    assert "jane" not in line
