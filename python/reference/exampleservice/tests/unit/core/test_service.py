"""Order use cases without a framework."""

import asyncio
from unittest.mock import create_autospec

import pytest

from exampleservice.core.audit import AuditResult
from exampleservice.core.errors import (
    DependencyUnavailableError,
    ForbiddenError,
    IdempotencyMismatchError,
    OrderNotFoundError,
)
from exampleservice.core.identity import Principal
from exampleservice.core.models import IdempotencyClaim, Money, Order, RecordedResponse, Sku
from exampleservice.core.service import OrderService
from tests.fakes import (
    READER,
    STRANGER,
    WRITER,
    FakeCatalog,
    FixedClock,
    MemoryOrderRepository,
    RecordingAudit,
)


class Fixture:
    """One service over fakes."""

    def __init__(self) -> None:
        self.catalog = FakeCatalog()
        self.repository = MemoryOrderRepository()
        self.audit = RecordingAudit()
        self.service = OrderService(self.repository, self.catalog, FixedClock(), self.audit)

    async def create(
        self, *, caller: Principal = WRITER, key: str = "key-1", sku: str = "sku-1"
    ) -> RecordedResponse:
        claim = IdempotencyClaim(caller.tenant_id, caller.subject, "order.create", key, sku)
        return await self.service.create(caller, Sku(sku), claim, _render)


def _render(order: Order) -> RecordedResponse:
    return RecordedResponse(201, str(order.id).encode())


@pytest.mark.asyncio
async def test_create_prices_and_audits_one_order() -> None:
    fixture = Fixture()

    created = await fixture.create()

    (order,) = fixture.repository.orders.values()
    assert created.body == str(order.id).encode()
    assert order.price == Money(1999, "USD")
    assert order.tenant_id == WRITER.tenant_id
    assert [(event.action, event.result) for event in fixture.audit.events] == [
        ("order.create", AuditResult.SUCCESS)
    ]


@pytest.mark.parametrize("cut", [asyncio.CancelledError(), DependencyUnavailableError("database")])
@pytest.mark.asyncio
async def test_write_that_was_cut_off_is_audited_as_unknown(
    cut: BaseException, monkeypatch: pytest.MonkeyPatch
) -> None:
    fixture = Fixture()
    add = create_autospec(fixture.repository.add, side_effect=cut)
    monkeypatch.setattr(fixture.repository, "add", add)

    with pytest.raises(type(cut)):
        await fixture.create()

    assert [event.result for event in fixture.audit.events] == [AuditResult.UNKNOWN]


@pytest.mark.asyncio
async def test_replay_returns_first_answer_without_new_effects() -> None:
    fixture = Fixture()
    first = await fixture.create()

    second = await fixture.create()

    assert second.replayed
    assert second.body == first.body
    assert len(fixture.repository.orders) == 1
    assert fixture.catalog.calls == 1
    assert len(fixture.audit.events) == 1


@pytest.mark.asyncio
async def test_key_reuse_with_other_input_is_rejected() -> None:
    fixture = Fixture()
    await fixture.create()

    with pytest.raises(IdempotencyMismatchError):
        await fixture.create(sku="sku-2")


@pytest.mark.asyncio
async def test_missing_role_is_denied_and_audited_before_any_effect() -> None:
    fixture = Fixture()

    with pytest.raises(ForbiddenError):
        await fixture.create(caller=READER)

    assert fixture.catalog.calls == 0
    assert [event.result for event in fixture.audit.events] == [AuditResult.DENIED]


@pytest.mark.asyncio
async def test_order_of_another_tenant_looks_absent() -> None:
    fixture = Fixture()
    await fixture.create()
    (order_id,) = fixture.repository.orders

    with pytest.raises(OrderNotFoundError):
        await fixture.service.get(STRANGER, order_id)


@pytest.mark.asyncio
async def test_pages_cover_every_order_once_newest_first() -> None:
    fixture = Fixture()
    for number in range(5):
        await fixture.create(key=f"key-{number}")

    seen, after = [], None
    for _ in range(3):
        page = await fixture.service.list_newest(READER, after=after, limit=2)
        seen += [order.id for order in page.items]
        after = page.next_after

    assert after is None
    assert seen == sorted(fixture.repository.orders, reverse=True)


@pytest.mark.parametrize(("amount", "currency"), [(-1, "USD"), (1, "usd"), (1, "US")])
def test_money_rejects_invalid_values(amount: int, currency: str) -> None:
    with pytest.raises(ValueError, match=r"amount_minor|currency"):
        Money(amount, currency)
