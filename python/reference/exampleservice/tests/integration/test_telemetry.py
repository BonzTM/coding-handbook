"""Database telemetry on a real connection."""

import pytest
from opentelemetry.sdk.metrics.export import InMemoryMetricReader, MetricsData
from opentelemetry.sdk.trace.export import SimpleSpanProcessor
from opentelemetry.sdk.trace.export.in_memory_span_exporter import InMemorySpanExporter

from exampleservice.config import Settings
from exampleservice.db.engine import create_engine, ping
from exampleservice.telemetry.otel import Telemetry


@pytest.mark.integration
@pytest.mark.asyncio
async def test_statements_and_pool_use_the_stable_names(
    settings: Settings, database_url: str
) -> None:
    reader, spans = InMemoryMetricReader(), InMemorySpanExporter()
    telemetry = Telemetry(
        settings, span_processors=[SimpleSpanProcessor(spans)], metric_readers=[reader]
    )
    engine = create_engine(database_url, pool_size=1, application_name="tests")
    telemetry.instrument_engine(engine)

    await ping(engine)
    await engine.dispose()

    data = reader.get_metrics_data()
    assert isinstance(data, MetricsData)
    names = {
        metric.name
        for resource in data.resource_metrics
        for scope in resource.scope_metrics
        for metric in scope.metrics
    }
    assert "db.client.connection.count" in names
    attributes = [dict(span.attributes or {}) for span in spans.get_finished_spans()]
    assert any(found.get("db.query.text") == "SELECT 1" for found in attributes)
