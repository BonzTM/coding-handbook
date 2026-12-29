"""Consumer-owned boundary Protocols."""

from datetime import datetime
from typing import Protocol

from exampleservice.core.identity import TenantId
from exampleservice.core.models import (
    IdempotencyClaim,
    Money,
    Order,
    OrderId,
    RecordedResponse,
    Sku,
)


class Clock(Protocol):
    """Wall clock used for domain timestamps."""

    def now(self) -> datetime:
        """Return one aware UTC instant."""
        ...


class OrderRepository(Protocol):
    """Persistence required by the order use cases."""

    async def find_recorded(self, claim: IdempotencyClaim) -> RecordedResponse | None:
        """Return the stored answer. Raise IdempotencyMismatchError on different input."""
        ...

    async def add(
        self, order: Order, claim: IdempotencyClaim, response: RecordedResponse
    ) -> RecordedResponse:
        """Claim the key, insert the order and store the answer in one transaction."""
        ...

    async def get(self, tenant_id: TenantId, order_id: OrderId) -> Order | None:
        """Return the order only when the tenant owns it."""
        ...

    async def list_newest(
        self, tenant_id: TenantId, *, after: OrderId | None, limit: int
    ) -> list[Order]:
        """Return at most `limit` orders that are older than `after`."""
        ...


class CatalogPort(Protocol):
    """Catalog behavior required by order creation."""

    async def price_for(self, sku: Sku) -> Money:
        """Return the current price, or raise DependencyUnavailableError."""
        ...
