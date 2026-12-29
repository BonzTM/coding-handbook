"""Hand-written fakes at the core-owned Protocol seams."""

from dataclasses import replace
from datetime import UTC, datetime

from exampleservice.core.audit import AuditEvent
from exampleservice.core.errors import (
    IdempotencyMismatchError,
    InvalidTokenError,
)
from exampleservice.core.identity import Principal, TenantId
from exampleservice.core.models import (
    IdempotencyClaim,
    Money,
    Order,
    OrderId,
    RecordedResponse,
    Sku,
)

NOW = datetime(2026, 1, 2, 3, 4, 5, tzinfo=UTC)
WRITER = Principal("user-1", TenantId("tenant-1"), frozenset({"orders.reader", "orders.writer"}))
READER = Principal("user-2", TenantId("tenant-1"), frozenset({"orders.reader"}))
STRANGER = Principal("user-3", TenantId("tenant-2"), WRITER.roles)


class FixedClock:
    """Wall clock that a test moves."""

    def __init__(self) -> None:
        self.value = NOW

    def now(self) -> datetime:
        return self.value


class FakeCatalog:
    """Catalog with one price and an optional failure."""

    def __init__(self) -> None:
        self.calls = 0
        self.failure: Exception | None = None

    async def price_for(self, _sku: Sku) -> Money:
        self.calls += 1
        if self.failure is not None:
            raise self.failure
        return Money(1999, "USD")


class MemoryOrderRepository:
    """Behavior of the port without durability. PostgreSQL tests prove the rest."""

    def __init__(self) -> None:
        self.orders: dict[OrderId, Order] = {}
        self._recorded: dict[tuple[str, ...], tuple[str, RecordedResponse]] = {}

    async def find_recorded(self, claim: IdempotencyClaim) -> RecordedResponse | None:
        found = self._recorded.get(_identity(claim))
        if found is None:
            return None
        if found[0] != claim.fingerprint:
            raise IdempotencyMismatchError
        return replace(found[1], replayed=True)

    async def add(
        self, order: Order, claim: IdempotencyClaim, response: RecordedResponse
    ) -> RecordedResponse:
        self.orders[order.id] = order
        self._recorded[_identity(claim)] = (claim.fingerprint, response)
        return response

    async def get(self, tenant_id: TenantId, order_id: OrderId) -> Order | None:
        order = self.orders.get(order_id)
        return order if order is not None and order.tenant_id == tenant_id else None

    async def list_newest(
        self, tenant_id: TenantId, *, after: OrderId | None, limit: int
    ) -> list[Order]:
        owned = [order for order in self.orders.values() if order.tenant_id == tenant_id]
        older = [order for order in owned if after is None or order.id < after]
        return sorted(older, key=lambda order: order.id, reverse=True)[:limit]


class RecordingAudit:
    """Audit sink that keeps the events."""

    def __init__(self) -> None:
        self.events: list[AuditEvent] = []

    def record(self, event: AuditEvent) -> None:
        self.events.append(event)


class TableAuthenticator:
    """Map a token to a principal by name."""

    def __init__(self) -> None:
        self._principals = {"writer": WRITER, "reader": READER, "stranger": STRANGER}

    async def authenticate(self, token: str | None) -> Principal:
        try:
            return self._principals[token or ""]
        except KeyError:
            raise InvalidTokenError from None


def _identity(claim: IdempotencyClaim) -> tuple[str, ...]:
    return (claim.tenant_id, claim.subject, claim.operation, claim.key)
