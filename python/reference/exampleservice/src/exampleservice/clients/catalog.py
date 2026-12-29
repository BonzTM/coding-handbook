"""Catalog adapter with one total budget for admission, attempts and backoff."""

import asyncio
import random
import time
from collections.abc import Awaitable, Callable
from dataclasses import dataclass
from urllib.parse import quote

import httpx2
from pydantic import BaseModel, ConfigDict, Field, ValidationError

from exampleservice.clients.http import ResponseTooLargeError, get_bounded
from exampleservice.clients.metrics import DependencyMetrics
from exampleservice.core.errors import DependencyUnavailableError
from exampleservice.core.models import Money, Sku

_RETRYABLE_STATUS = frozenset({429, 502, 503, 504})
_BACKOFF_BASE_SECONDS = 0.1
_BACKOFF_CAP_SECONDS = 2.0
_MAX_RESPONSE_BYTES = 64 * 1024


@dataclass(frozen=True, slots=True)
class CatalogLimits:
    """Bounds for one logical call."""

    max_attempts: int
    total_timeout_seconds: float
    concurrency: int


class CatalogPrice(BaseModel):
    """Tolerant DTO: the catalog may add properties."""

    model_config = ConfigDict(extra="ignore", strict=True, hide_input_in_errors=True)

    amount_minor: int = Field(alias="amountMinor", ge=0)
    currency: str = Field(pattern=r"^[A-Z]{3}$")


class CatalogClient:
    """HTTPX2-backed CatalogPort implementation."""

    def __init__(
        self,
        client: httpx2.AsyncClient,
        limits: CatalogLimits,
        metrics: DependencyMetrics,
        *,
        sleep: Callable[[float], Awaitable[None]] = asyncio.sleep,
        monotonic: Callable[[], float] = time.monotonic,
        uniform: Callable[[float, float], float] = random.uniform,
    ) -> None:
        self._client = client
        self._limits = limits
        self._metrics = metrics
        self._sleep = sleep
        self._monotonic = monotonic
        self._uniform = uniform
        self._admission = asyncio.Semaphore(limits.concurrency)

    async def price_for(self, sku: Sku) -> Money:
        """Fetch one price. The total budget covers the wait for admission too."""
        with self._metrics.measure():
            try:
                async with asyncio.timeout(self._limits.total_timeout_seconds), self._admission:
                    return await self._attempts(f"v1/catalog/{quote(sku, safe='')}")
            except (TimeoutError, httpx2.TransportError, ResponseTooLargeError) as error:
                raise DependencyUnavailableError("catalog") from error

    async def _attempts(self, path: str) -> Money:
        deadline = self._monotonic() + self._limits.total_timeout_seconds
        for attempt in range(1, self._limits.max_attempts + 1):
            is_last = attempt == self._limits.max_attempts
            retry_after = 0.0
            try:
                response = await get_bounded(self._client, path, max_bytes=_MAX_RESPONSE_BYTES)
                if response.status_code not in _RETRYABLE_STATUS:
                    return _parse(response)
                retry_after = _retry_after_seconds(response)
            except httpx2.TransportError:
                if is_last:
                    raise
            if not is_last:
                await self._back_off(attempt, retry_after, deadline)
        raise DependencyUnavailableError("catalog")

    async def _back_off(self, attempt: int, retry_after: float, deadline: float) -> None:
        ceiling = min(_BACKOFF_CAP_SECONDS, _BACKOFF_BASE_SECONDS * 2 ** (attempt - 1))
        delay = max(self._uniform(0.0, ceiling), retry_after)
        if self._monotonic() + delay >= deadline:
            raise DependencyUnavailableError("catalog")
        await self._sleep(delay)
        self._metrics.count_retry()


def _parse(response: httpx2.Response) -> Money:
    try:
        response.raise_for_status()
        price = CatalogPrice.model_validate_json(response.content)
    except (httpx2.HTTPStatusError, ValidationError) as error:
        raise DependencyUnavailableError("catalog") from error
    return Money(price.amount_minor, price.currency)


def _retry_after_seconds(response: httpx2.Response) -> float:
    value: str = response.headers.get("retry-after", "")
    return float(value) if value.isascii() and value.isdigit() else 0.0
