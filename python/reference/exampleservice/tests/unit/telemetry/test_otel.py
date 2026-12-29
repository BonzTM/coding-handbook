"""Metric names, trace propagation and a bounded flush."""

import asyncio
import socket
import time
from collections.abc import Iterator

import httpx2
import pytest
from opentelemetry.sdk.metrics.export import HistogramDataPoint, InMemoryMetricReader, MetricsData
from opentelemetry.sdk.trace.export import SimpleSpanProcessor
from opentelemetry.sdk.trace.export.in_memory_span_exporter import InMemorySpanExporter
from pydantic import HttpUrl

from exampleservice.clients.metrics import DependencyMetrics
from exampleservice.config import Settings
from exampleservice.telemetry.otel import DURATION_BOUNDARIES_SECONDS, Telemetry
from tests.conftest import Harness

_TRACE_ID = "4bf92f3577b34da6a3ce929d0e0e4736"
_TRACEPARENT = f"00-{_TRACE_ID}-00f067aa0ba902b7-01"


def _points(reader: InMemoryMetricReader, name: str) -> list[dict[str, object]]:
    data = reader.get_metrics_data()
    assert isinstance(data, MetricsData)
    return [
        dict(point.attributes or {})
        for resource in data.resource_metrics
        for scope in resource.scope_metrics
        for metric in scope.metrics
        if metric.name == name
        for point in metric.data.data_points
        if isinstance(point, HistogramDataPoint)
    ]


@pytest.mark.asyncio
async def test_every_request_is_measured_except_probes(http: Harness) -> None:
    http.catalog.failure = RuntimeError("broken")
    await http.client.get("/orders")
    await http.client.get("/absent")
    await http.client.get("/orders", headers={"Authorization": "none"})
    await http.client.post("/orders", headers={"Idempotency-Key": "k"}, json={"sku": "a"})
    await http.client.get("/livez")
    await http.client.get("/readyz")

    points = _points(http.metrics, "http.server.request.duration")
    assert {
        (p["http.request.method"], p.get("http.route"), p["http.response.status_code"])
        for p in points
    } == {
        ("GET", "/orders", 200),
        ("GET", None, 404),
        ("GET", None, 401),
        ("POST", "/orders", 500),
    }


@pytest.mark.asyncio
async def test_server_span_joins_the_incoming_trace(http: Harness) -> None:
    await http.client.get("/orders?cursor=private", headers={"traceparent": _TRACEPARENT})

    (span,) = http.spans.get_finished_spans()
    assert span.name == "GET /orders"
    assert span.context is not None
    assert f"{span.context.trace_id:032x}" == _TRACE_ID
    assert (span.attributes or {})["url.path"] == "/orders"
    assert "private" not in span.to_json()


@pytest.mark.asyncio
async def test_client_calls_propagate_and_use_stable_names(settings: Settings) -> None:
    reader, spans = InMemoryMetricReader(), InMemorySpanExporter()
    telemetry = Telemetry(
        settings, span_processors=[SimpleSpanProcessor(spans)], metric_readers=[reader]
    )
    seen: list[str] = []

    def answer(request: httpx2.Request) -> httpx2.Response:
        seen.append(request.headers["traceparent"])
        return httpx2.Response(200)

    async with httpx2.AsyncClient(transport=httpx2.MockTransport(answer)) as client:
        telemetry.instrument_client(client)
        await client.get("https://catalog.example.com/items?email=private")

    (span,) = spans.get_finished_spans()
    assert span.context is not None
    assert f"{span.context.trace_id:032x}" in seen[0]
    assert (span.attributes or {})["url.full"] == "https://catalog.example.com/items"
    assert "private" not in span.to_json()
    assert len(_points(reader, "http.client.request.duration")) == 1


def test_durations_in_seconds_use_boundaries_in_seconds(settings: Settings) -> None:
    reader = InMemoryMetricReader()
    telemetry = Telemetry(settings, metric_readers=[reader])

    with DependencyMetrics(telemetry.meter_provider, "catalog").measure():
        pass

    data = reader.get_metrics_data()
    assert isinstance(data, MetricsData)
    (metric,) = data.resource_metrics[0].scope_metrics[0].metrics
    (point,) = metric.data.data_points
    assert isinstance(point, HistogramDataPoint)
    assert tuple(point.explicit_bounds) == DURATION_BOUNDARIES_SECONDS
    assert dict(point.attributes or {}) == {"dependency": "catalog", "outcome": "success"}


@pytest.fixture
def silent_collector() -> Iterator[str]:
    """Accept connections and never answer."""
    with socket.create_server(("127.0.0.1", 0)) as listener:
        yield f"http://127.0.0.1:{listener.getsockname()[1]}"


@pytest.mark.asyncio
async def test_dead_collector_does_not_hold_shutdown(
    settings: Settings, silent_collector: str, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("OTEL_EXPORTER_OTLP_ENDPOINT", silent_collector)
    endpoint = {"otel_exporter_otlp_endpoint": HttpUrl(silent_collector)}
    telemetry = Telemetry(settings.model_copy(update=endpoint))
    telemetry.tracer_provider.get_tracer("test").start_span("lost").end()

    started = time.monotonic()
    await telemetry.shutdown(0.2)

    assert time.monotonic() - started < 2.0
    await asyncio.sleep(0)
