"""Order use cases. Each one authorizes before it acts."""

import asyncio
from collections.abc import Callable
from uuid import uuid7

from exampleservice.core.audit import AuditEvent, AuditResult, AuditSink
from exampleservice.core.errors import (
    DependencyUnavailableError,
    ForbiddenError,
    OrderNotFoundError,
)
from exampleservice.core.identity import Principal
from exampleservice.core.models import (
    IdempotencyClaim,
    Order,
    OrderId,
    OrderPage,
    RecordedResponse,
    Sku,
)
from exampleservice.core.ports import CatalogPort, Clock, OrderRepository

READER = "orders.reader"
WRITER = "orders.writer"


class OrderService:
    """Create and read the orders of one tenant."""

    def __init__(
        self,
        repository: OrderRepository,
        catalog: CatalogPort,
        clock: Clock,
        audit: AuditSink,
    ) -> None:
        self._repository = repository
        self._catalog = catalog
        self._clock = clock
        self._audit = audit

    async def create(
        self,
        principal: Principal,
        sku: Sku,
        claim: IdempotencyClaim,
        render: Callable[[Order], RecordedResponse],
    ) -> RecordedResponse:
        """Price and persist one order, or return the answer of the first attempt."""
        self._authorize(principal, WRITER, "order.create", "orders")
        recorded = await self._repository.find_recorded(claim)
        if recorded is not None:
            return recorded
        # The catalog call stays outside the database transaction.
        price = await self._catalog.price_for(sku)
        order = Order(OrderId(uuid7()), principal.tenant_id, sku, price, self._clock.now())
        try:
            response = await self._repository.add(order, claim, render(order))
        except asyncio.CancelledError, DependencyUnavailableError:
            self._record_create(order, AuditResult.UNKNOWN, principal)
            raise
        if not response.replayed:
            self._record_create(order, AuditResult.SUCCESS, principal)
        return response

    def _record_create(self, order: Order, result: AuditResult, principal: Principal) -> None:
        self._audit.record(AuditEvent("order.create", str(order.id), result, principal))

    async def get(self, principal: Principal, order_id: OrderId) -> Order:
        """Return one order that the tenant owns."""
        self._authorize(principal, READER, "order.read", str(order_id))
        order = await self._repository.get(principal.tenant_id, order_id)
        if order is None:
            raise OrderNotFoundError
        return order

    async def list_newest(
        self, principal: Principal, *, after: OrderId | None, limit: int
    ) -> OrderPage:
        """Return one page, newest first."""
        self._authorize(principal, READER, "order.list", "orders")
        found = await self._repository.list_newest(
            principal.tenant_id, after=after, limit=limit + 1
        )
        items = tuple(found[:limit])
        return OrderPage(items, items[-1].id if len(found) > limit else None)

    def _authorize(self, principal: Principal, role: str, action: str, resource: str) -> None:
        if role in principal.roles:
            return
        self._audit.record(AuditEvent(action, resource, AuditResult.DENIED, principal))
        raise ForbiddenError(role)
