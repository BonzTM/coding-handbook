"""Database telemetry on a real connection."""

import logging
import traceback
from collections.abc import Iterator

import pytest
from opentelemetry.instrumentation.sqlalchemy import SQLAlchemyInstrumentor
from opentelemetry.sdk.metrics.export import InMemoryMetricReader, MetricsData
from opentelemetry.sdk.trace.export import SimpleSpanProcessor
from opentelemetry.sdk.trace.export.in_memory_span_exporter import InMemorySpanExporter
from sqlalchemy import text
from sqlalchemy.exc import DBAPIError

from exampleservice.config import Settings
from exampleservice.db.engine import create_engine, ping
from exampleservice.telemetry.logging import JsonFormatter
from exampleservice.telemetry.otel import Telemetry


@pytest.fixture
def instrumentor() -> Iterator[None]:
    """Undo the instrumentation. The library accepts one engine for each process."""
    yield
    SQLAlchemyInstrumentor().uninstrument()


@pytest.mark.integration
@pytest.mark.usefixtures("instrumentor")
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


@pytest.mark.parametrize(
    ("statement", "code"),
    [
        ("INSERT INTO pg_temp.contact VALUES (:email)", "SQLSTATE 23514, constraint contact_"),
        ("SELECT CAST(:email AS int)", "SQLSTATE 22000"),
        ("SELECT CAST(CAST(:email AS text) AS date)", "SQLSTATE 22007"),
    ],
)
@pytest.mark.integration
@pytest.mark.usefixtures("instrumentor")
@pytest.mark.asyncio
async def test_refused_value_reaches_neither_the_log_nor_a_span(
    settings: Settings, database_url: str, statement: str, code: str
) -> None:
    spans = InMemorySpanExporter()
    telemetry = Telemetry(settings, span_processors=[SimpleSpanProcessor(spans)])
    engine = create_engine(database_url, pool_size=1, application_name="tests")
    telemetry.instrument_engine(engine)
    email = "bob@example.org"

    async with engine.connect() as connection:
        await connection.execute(text("CREATE TEMP TABLE contact (email text CHECK (email = ''))"))
        with pytest.raises(DBAPIError) as failure:
            await connection.execute(text(statement), {"email": email})
    await engine.dispose()

    assert email in "".join(traceback.format_exception(failure.value))
    record = logging.makeLogRecord({"exc_info": (type(failure.value), failure.value, None)})
    line = JsonFormatter("orders", "test").format(record)
    exported = [span.to_json() for span in spans.get_finished_spans()]
    failed = [span for span in spans.get_finished_spans() if not span.status.is_ok]
    assert [(span.attributes or {}).get("error.type") for span in failed] == [code[9:14]]
    assert code in line
    assert email not in line + "".join(exported)
