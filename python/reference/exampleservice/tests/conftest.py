"""Suite-wide settings and the HTTP harness."""

from collections.abc import AsyncIterator
from dataclasses import dataclass

import httpx2
import pytest
import pytest_asyncio
from fastapi import FastAPI
from opentelemetry.sdk.metrics.export import InMemoryMetricReader
from opentelemetry.sdk.trace.export import SimpleSpanProcessor
from opentelemetry.sdk.trace.export.in_memory_span_exporter import InMemorySpanExporter
from pydantic import HttpUrl, SecretStr

from exampleservice.config import Settings
from exampleservice.core.service import OrderService
from exampleservice.lifecycle import Lifecycle
from exampleservice.main import HttpDependencies, build_http_app
from exampleservice.telemetry.health import Readiness
from exampleservice.telemetry.otel import Telemetry
from tests.fakes import (
    FakeCatalog,
    FixedClock,
    MemoryOrderRepository,
    RecordingAudit,
    TableAuthenticator,
)


@dataclass(frozen=True, slots=True)
class Harness:
    """One HTTP app over fakes, with its observable side effects."""

    app: FastAPI
    client: httpx2.AsyncClient
    catalog: FakeCatalog
    repository: MemoryOrderRepository
    audit: RecordingAudit
    lifecycle: Lifecycle
    metrics: InMemoryMetricReader
    spans: InMemorySpanExporter


@pytest.fixture
def settings() -> Settings:
    """Return complete settings that need no environment."""
    return Settings(
        app_env="test",
        database_url=SecretStr("postgresql://app:db-secret@database.invalid/app"),
        auth_issuer="https://identity.example.com",
        auth_audience="orders",
        catalog_base_url=HttpUrl("https://catalog.example.com"),
        catalog_api_key=SecretStr("catalog-secret"),
        request_timeout_seconds=0.2,
        http_max_body_bytes=1024,
    )


@pytest_asyncio.fixture
async def http(settings: Settings) -> AsyncIterator[Harness]:
    """Serve the HTTP layer in process."""
    catalog, repository, audit = FakeCatalog(), MemoryOrderRepository(), RecordingAudit()
    lifecycle, metrics, spans = Lifecycle(), InMemoryMetricReader(), InMemorySpanExporter()
    telemetry = Telemetry(
        settings, span_processors=[SimpleSpanProcessor(spans)], metric_readers=[metrics]
    )
    dependencies = HttpDependencies(
        OrderService(repository, catalog, FixedClock(), audit),
        TableAuthenticator(),
        audit,
        Readiness(lifecycle, {}),
    )
    app = build_http_app(settings, dependencies, telemetry)
    lifecycle.start()
    transport = httpx2.ASGITransport(app=app)
    async with httpx2.AsyncClient(
        transport=transport,
        base_url="http://service",
        headers={"Authorization": "Bearer writer"},
    ) as client:
        yield Harness(app, client, catalog, repository, audit, lifecycle, metrics, spans)
