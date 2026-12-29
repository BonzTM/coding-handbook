"""Composition root: build every resource, wire the app, own the lifetime."""

import asyncio
import contextlib
import logging
from collections.abc import AsyncIterator, Sequence
from dataclasses import dataclass
from datetime import UTC, datetime

import httpx2
from fastapi import FastAPI
from sqlalchemy.ext.asyncio import AsyncEngine
from starlette.middleware import Middleware
from starlette.types import Lifespan

from exampleservice import __version__
from exampleservice.api.http.health import build_health_router
from exampleservice.api.http.middleware import (
    AccessLogMiddleware,
    AdmissionMiddleware,
    AuthenticationMiddleware,
    Authenticator,
    BodyLimitMiddleware,
    DeadlineMiddleware,
    DisconnectMiddleware,
    EnvelopeMiddleware,
    RecoveryMiddleware,
)
from exampleservice.api.http.orders import build_orders_router
from exampleservice.api.http.problems import install_exception_handlers
from exampleservice.clients.catalog import CatalogClient, CatalogLimits
from exampleservice.clients.identity import (
    DevelopmentAuthenticator,
    SigningKeys,
    TokenAuthenticator,
)
from exampleservice.clients.metrics import DependencyMetrics
from exampleservice.config import Settings
from exampleservice.core.audit import AuditSink
from exampleservice.core.service import OrderService
from exampleservice.db.engine import Sessions, create_engine, create_sessions, ping
from exampleservice.db.idempotency import IdempotencyRetention
from exampleservice.db.orders import PostgresOrderRepository
from exampleservice.lifecycle import Lifecycle
from exampleservice.telemetry.audit import LogAuditSink
from exampleservice.telemetry.health import Check, Readiness
from exampleservice.telemetry.otel import Telemetry
from exampleservice.workers.polling import PollingWorker, Schedule, finish_within

_LOGGER = logging.getLogger(__name__)
_RETENTION_BATCH = 500
_WORKER_PASS_SECONDS = 5.0
_KEY_REFRESH_SECONDS = 3600.0


class SystemClock:
    """Production UTC wall clock."""

    def now(self) -> datetime:
        """Return one aware UTC instant."""
        return datetime.now(UTC)


@dataclass(frozen=True, slots=True)
class HttpDependencies:
    """What the HTTP layer needs. Tests pass fakes here."""

    orders: OrderService
    authenticator: Authenticator
    audit: AuditSink
    readiness: Readiness


@dataclass(frozen=True, slots=True)
class Resources:
    """Process-wide resources that shutdown must close."""

    engine: AsyncEngine
    probe_engine: AsyncEngine  # one connection, so that a full pool does not fail readiness
    catalog_http: httpx2.AsyncClient
    identity_http: httpx2.AsyncClient
    telemetry: Telemetry


def create_app(settings: Settings, lifecycle: Lifecycle) -> FastAPI:
    """Build the service. This opens no connection."""
    resources = _open_resources(settings)
    clock = SystemClock()
    sessions = create_sessions(resources.engine)
    audit = LogAuditSink()
    catalog = CatalogClient(
        resources.catalog_http,
        _catalog_limits(settings),
        DependencyMetrics(resources.telemetry.meter_provider, "catalog"),
    )
    orders = OrderService(PostgresOrderRepository(sessions, clock), catalog, clock, audit)
    authenticator, keys = _authentication(settings, resources.identity_http)
    checks: dict[str, Check] = {"database": lambda: ping(resources.probe_engine)}
    workers = [_retention_worker(settings, resources, sessions, clock)]
    if keys is not None:
        checks["identity provider"] = keys.ensure_loaded
        workers.append(_key_worker(keys, resources))
    dependencies = HttpDependencies(orders, authenticator, audit, Readiness(lifecycle, checks))
    return build_http_app(
        settings,
        dependencies,
        resources.telemetry,
        lifespan=lambda _app: _lifespan(settings, lifecycle, resources, workers),
    )


def build_http_app(
    settings: Settings,
    dependencies: HttpDependencies,
    telemetry: Telemetry,
    *,
    lifespan: Lifespan[FastAPI] | None = None,
) -> FastAPI:
    """Wire routes and middleware. The middleware list runs from outside to inside."""
    app = FastAPI(
        title=settings.otel_service_name,
        version=__version__,
        lifespan=lifespan,
        openapi_url=None,  # `make openapi` writes the document; production does not serve it
        telemetry=telemetry.fastapi_config(),
        middleware=[
            Middleware(EnvelopeMiddleware),
            Middleware(AccessLogMiddleware),
            Middleware(DisconnectMiddleware),
            Middleware(RecoveryMiddleware),
            Middleware(AdmissionMiddleware, limit=settings.http_concurrency),
            Middleware(BodyLimitMiddleware, max_bytes=settings.http_max_body_bytes),
            Middleware(DeadlineMiddleware, seconds=settings.request_timeout_seconds),
            Middleware(
                AuthenticationMiddleware,
                authenticator=dependencies.authenticator,
                audit=dependencies.audit,
            ),
        ],
    )
    install_exception_handlers(app)
    app.include_router(build_health_router(dependencies.readiness))
    app.include_router(build_orders_router(dependencies.orders))
    return app


@contextlib.asynccontextmanager
async def _lifespan(
    settings: Settings,
    lifecycle: Lifecycle,
    resources: Resources,
    workers: Sequence[PollingWorker],
) -> AsyncIterator[None]:
    """Run the workers beside the server, then close users before their resources."""
    try:
        async with asyncio.TaskGroup() as tasks:
            running = [
                tasks.create_task(supervise(worker, lifecycle), name=worker.name)
                for worker in workers
            ]
            lifecycle.start()
            yield
            lifecycle.begin_drain()
            await finish_within(running, _worker_budget(settings, lifecycle))
    finally:
        await _close(resources, settings.shutdown_close_seconds / 2)


def _worker_budget(settings: Settings, lifecycle: Lifecycle) -> float:
    """Give a pass the same time as a request. Uvicorn comes here as soon as none is open."""
    in_flight = settings.shutdown_delay_seconds + settings.shutdown_work_seconds
    return max(settings.shutdown_close_seconds / 2, in_flight - lifecycle.seconds_draining())


def _retention_worker(
    settings: Settings, resources: Resources, sessions: Sessions, clock: SystemClock
) -> PollingWorker:
    retention = IdempotencyRetention(sessions, clock.now, _RETENTION_BATCH)
    return PollingWorker(
        "idempotency-retention",
        retention.purge_batch,
        lambda: ping(resources.probe_engine),
        Schedule(settings.retention_interval_seconds, _WORKER_PASS_SECONDS),
        resources.telemetry.meter_provider,
    )


def _key_worker(keys: SigningKeys, resources: Resources) -> PollingWorker:
    return PollingWorker(
        "signing-key-refresh",
        keys.refresh,
        keys.ping,
        Schedule(_KEY_REFRESH_SECONDS, _WORKER_PASS_SECONDS),
        resources.telemetry.meter_provider,
    )


async def supervise(worker: PollingWorker, lifecycle: Lifecycle) -> None:
    """Fail liveness if the loop itself dies. The platform then restarts the process."""
    try:
        await worker.run(lifecycle.draining)
    except Exception:
        _LOGGER.exception("worker loop died", extra={"worker": worker.name})
        lifecycle.fail()


async def _close(resources: Resources, seconds: float) -> None:
    with contextlib.suppress(TimeoutError):
        async with asyncio.timeout(seconds / 2):
            await resources.catalog_http.aclose()
            await resources.identity_http.aclose()
            await resources.engine.dispose()
            await resources.probe_engine.dispose()
    await resources.telemetry.shutdown(seconds / 2)


def _open_resources(settings: Settings) -> Resources:
    attempt = httpx2.Timeout(settings.catalog_attempt_timeout_seconds)
    database_url = settings.database_url.get_secret_value()
    resources = Resources(
        engine=create_engine(
            database_url,
            pool_size=settings.database_pool_size,
            application_name=settings.otel_service_name,
        ),
        probe_engine=create_engine(
            database_url, pool_size=1, application_name=f"{settings.otel_service_name}-probe"
        ),
        catalog_http=httpx2.AsyncClient(
            base_url=str(settings.catalog_base_url),
            headers={"Authorization": f"Bearer {settings.catalog_api_key.get_secret_value()}"},
            timeout=attempt,
            limits=httpx2.Limits(max_connections=settings.catalog_concurrency),
        ),
        identity_http=httpx2.AsyncClient(timeout=httpx2.Timeout(1.0)),
        telemetry=Telemetry(settings),
    )
    resources.telemetry.instrument_engine(resources.engine)
    resources.telemetry.instrument_client(resources.catalog_http)
    resources.telemetry.instrument_client(resources.identity_http)
    return resources


def _catalog_limits(settings: Settings) -> CatalogLimits:
    return CatalogLimits(
        max_attempts=settings.catalog_max_attempts,
        total_timeout_seconds=settings.catalog_total_timeout_seconds,
        concurrency=settings.catalog_concurrency,
    )


def _authentication(
    settings: Settings, client: httpx2.AsyncClient
) -> tuple[Authenticator, SigningKeys | None]:
    if settings.auth_issuer is None or settings.auth_audience is None or not settings.auth_enabled:
        return DevelopmentAuthenticator(), None
    jwks_url = str(settings.auth_jwks_url) if settings.auth_jwks_url else None
    keys = SigningKeys(client, settings.auth_issuer, jwks_url=jwks_url)
    authenticator = TokenAuthenticator(
        keys, issuer=settings.auth_issuer, audience=settings.auth_audience
    )
    return authenticator, keys
