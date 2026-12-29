"""OpenTelemetry ownership. The SDK reads the standard OTEL_* variables."""

import asyncio
import contextlib
import os
import threading
from collections.abc import Sequence
from typing import override

import httpx2
from fastapi.telemetry import TelemetryConfig
from opentelemetry.context import Context
from opentelemetry.exporter.otlp.proto.http.metric_exporter import OTLPMetricExporter
from opentelemetry.exporter.otlp.proto.http.trace_exporter import OTLPSpanExporter
from opentelemetry.instrumentation.httpx import HTTPX2ClientInstrumentor
from opentelemetry.instrumentation.sqlalchemy import SQLAlchemyInstrumentor
from opentelemetry.sdk.metrics import Histogram, MeterProvider
from opentelemetry.sdk.metrics.export import MetricReader, PeriodicExportingMetricReader
from opentelemetry.sdk.metrics.view import ExplicitBucketHistogramAggregation, View
from opentelemetry.sdk.resources import Resource
from opentelemetry.sdk.trace import Event, ReadableSpan, Span, SpanProcessor, TracerProvider
from opentelemetry.sdk.trace.export import BatchSpanProcessor
from opentelemetry.trace import Status
from sqlalchemy import event
from sqlalchemy.engine import ExceptionContext
from sqlalchemy.ext.asyncio import AsyncEngine
from starlette.types import Scope

from exampleservice import __version__
from exampleservice.config import Settings

# The SDK defaults suit milliseconds. These are the boundaries of the HTTP semantic
# conventions. Add the threshold of each latency objective, or it cannot be measured.
DURATION_BOUNDARIES_SECONDS = (
    0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0,
)  # fmt: skip
_SECONDS_VIEW = View(
    instrument_type=Histogram,
    instrument_unit="s",
    aggregation=ExplicitBucketHistogramAggregation(DURATION_BOUNDARIES_SECONDS),
)
PROBE_PATHS = frozenset({"/livez", "/readyz"})


class Telemetry:
    """Own the providers. Without an OTLP endpoint they export nothing."""

    def __init__(
        self,
        settings: Settings,
        *,
        span_processors: Sequence[SpanProcessor] = (),
        metric_readers: Sequence[MetricReader] = (),
    ) -> None:
        # The contrib instrumentations emit the pre-stable names unless this is set.
        os.environ.setdefault("OTEL_SEMCONV_STABILITY_OPT_IN", "http,database")
        readers = list(metric_readers)
        processors = list(span_processors)
        if settings.otel_exporter_otlp_endpoint is not None:
            readers.append(PeriodicExportingMetricReader(OTLPMetricExporter()))
            processors.append(BatchSpanProcessor(OTLPSpanExporter()))
        resource = Resource.create(
            {
                "service.name": settings.otel_service_name,
                "service.version": __version__,
                "deployment.environment.name": settings.app_env,
            }
        )
        # An exit hook would flush again without a limit, so `shutdown` owns the flush.
        self.tracer_provider = TracerProvider(resource=resource, shutdown_on_exit=False)
        self.meter_provider = MeterProvider(
            readers, resource=resource, shutdown_on_exit=False, views=[_SECONDS_VIEW]
        )
        for processor in processors:
            self.tracer_provider.add_span_processor(_Redacting(processor))

    def fastapi_config(self) -> TelemetryConfig:
        """Use the native FastAPI spans and `http.server.request.duration`."""
        return {
            "tracer_provider": self.tracer_provider,
            "meter_provider": self.meter_provider,
            "logs": False,
            "operation_spans": False,
            "exclude": _is_probe,
        }

    def instrument_client(self, client: httpx2.AsyncClient) -> None:
        """Add client spans and W3C propagation to one client."""
        HTTPX2ClientInstrumentor.instrument_client(
            client, tracer_provider=self.tracer_provider, meter_provider=self.meter_provider
        )

    def instrument_engine(self, engine: AsyncEngine) -> None:
        """Add a span for each statement. The library ignores a second call in the process."""
        # This listener must come first, because the library ends the span in its own one.
        event.listen(engine.sync_engine, "handle_error", _name_error)
        SQLAlchemyInstrumentor().instrument(
            engine=engine.sync_engine,
            tracer_provider=self.tracer_provider,
            meter_provider=self.meter_provider,
        )

    async def shutdown(self, timeout_seconds: float) -> None:
        """Flush within the limit. A dead collector must not hold the process.

        The SDK flush blocks. A daemon thread can be abandoned; an executor thread cannot.
        """
        loop = asyncio.get_running_loop()
        finished = asyncio.Event()

        def flush() -> None:
            self.tracer_provider.shutdown()
            self.meter_provider.shutdown()
            with contextlib.suppress(RuntimeError):  # the loop closed after the limit
                loop.call_soon_threadsafe(finished.set)

        threading.Thread(target=flush, name="telemetry-flush", daemon=True).start()
        with contextlib.suppress(TimeoutError):
            async with asyncio.timeout(timeout_seconds):
                await finished.wait()


class _Redacting(SpanProcessor):
    """Remove query strings and exception text before export. Instrumentations record both.

    An attribute cannot be deleted from a live span, so a copy goes to the inner processor.
    """

    def __init__(self, inner: SpanProcessor) -> None:
        self._inner = inner

    @override
    def on_start(self, span: Span, parent_context: Context | None = None) -> None:
        self._inner.on_start(span, parent_context)

    @override
    def on_end(self, span: ReadableSpan) -> None:
        self._inner.on_end(_redact(span))

    @override
    def shutdown(self) -> None:
        self._inner.shutdown()

    @override
    def force_flush(self, timeout_millis: int = 30_000) -> bool:
        return self._inner.force_flush(timeout_millis)


def _redact(span: ReadableSpan) -> ReadableSpan:
    """Drop what the log rules forbid. The error record has the safe message."""
    attributes = dict(span.attributes or {})
    attributes.pop("url.query", None)
    url = attributes.get("url.full")
    if isinstance(url, str):
        attributes["url.full"] = url.partition("?")[0]
    return ReadableSpan(
        span.name,
        context=span.context,
        parent=span.parent,
        resource=span.resource,
        attributes=attributes,
        events=[_redact_event(item) for item in span.events],
        links=span.links,
        kind=span.kind,
        status=Status(span.status.status_code),
        start_time=span.start_time,
        end_time=span.end_time,
        instrumentation_scope=span.instrumentation_scope,
    )


def _redact_event(item: Event) -> Event:
    hidden = {"exception.message", "exception.stacktrace"}
    attributes = {k: v for k, v in (item.attributes or {}).items() if k not in hidden}
    return Event(item.name, attributes, item.timestamp)


def _name_error(context: ExceptionContext) -> None:
    """Set `error.type`. The library records only the text, which `_redact` removes."""
    span = getattr(context.execution_context, "_otel_span", None)
    if span is not None:
        error = context.original_exception
        span.set_attribute("error.type", getattr(error, "sqlstate", None) or type(error).__name__)


def _is_probe(scope: Scope) -> bool:
    return scope.get("path") in PROBE_PATHS
