"""PostgreSQL OrderRepository."""

from datetime import UTC

from sqlalchemy import select

from exampleservice.core.identity import TenantId
from exampleservice.core.models import (
    IdempotencyClaim,
    Money,
    Order,
    OrderId,
    RecordedResponse,
    Sku,
)
from exampleservice.core.ports import Clock
from exampleservice.db import idempotency
from exampleservice.db.engine import Sessions, transaction
from exampleservice.db.tables import OrderRow


class PostgresOrderRepository:
    """Each method owns one short transaction. Every query filters by tenant."""

    def __init__(self, sessions: Sessions, clock: Clock) -> None:
        self._sessions = sessions
        self._clock = clock

    async def find_recorded(self, claim: IdempotencyClaim) -> RecordedResponse | None:
        """Return the stored answer of an earlier attempt."""
        async with transaction(self._sessions) as session:
            return await idempotency.find_recorded(session, claim, self._clock.now())

    async def add(
        self, order: Order, claim: IdempotencyClaim, response: RecordedResponse
    ) -> RecordedResponse:
        """Insert the order and the answer together, or neither."""
        now = self._clock.now()
        async with transaction(self._sessions) as session:
            await idempotency.lock_claim(session, claim)
            recorded = await idempotency.find_recorded(session, claim, now)
            if recorded is not None:
                return recorded
            await idempotency.store(session, claim, response, now)
            session.add(_to_row(order))
        return response

    async def get(self, tenant_id: TenantId, order_id: OrderId) -> Order | None:
        """Return one order of this tenant."""
        query = select(OrderRow).where(OrderRow.tenant_id == tenant_id, OrderRow.id == order_id)
        async with transaction(self._sessions) as session:
            row = await session.scalar(query)
        return _to_order(row) if row is not None else None

    async def list_newest(
        self, tenant_id: TenantId, *, after: OrderId | None, limit: int
    ) -> list[Order]:
        """Page by identifier. UUIDv7 values sort by creation time."""
        query = select(OrderRow).where(OrderRow.tenant_id == tenant_id)
        if after is not None:
            query = query.where(OrderRow.id < after)
        async with transaction(self._sessions) as session:
            rows = await session.scalars(query.order_by(OrderRow.id.desc()).limit(limit))
            return [_to_order(row) for row in rows]


def _to_row(order: Order) -> OrderRow:
    return OrderRow(
        id=order.id,
        tenant_id=order.tenant_id,
        sku=order.sku,
        amount_minor=order.price.amount_minor,
        currency=order.price.currency,
        created_at=order.created_at,
    )


def _to_order(row: OrderRow) -> Order:
    return Order(
        id=OrderId(row.id),
        tenant_id=TenantId(row.tenant_id),
        sku=Sku(row.sku),
        price=Money(row.amount_minor, row.currency),
        created_at=row.created_at.astimezone(UTC),
    )
