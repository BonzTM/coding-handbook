"""Orders and idempotency on real PostgreSQL."""

import asyncio
from datetime import timedelta
from uuid import uuid7

import pytest
from sqlalchemy import func, select
from sqlalchemy.exc import IntegrityError
from sqlalchemy.ext.asyncio import AsyncEngine

from exampleservice.core.errors import (
    DependencyUnavailableError,
    IdempotencyInProgressError,
    IdempotencyMismatchError,
)
from exampleservice.core.models import (
    IdempotencyClaim,
    Money,
    Order,
    OrderId,
    RecordedResponse,
    Sku,
)
from exampleservice.core.service import OrderService
from exampleservice.db import idempotency
from exampleservice.db.engine import Sessions, create_engine, create_sessions, transaction
from exampleservice.db.idempotency import IdempotencyRetention
from exampleservice.db.orders import PostgresOrderRepository
from exampleservice.db.tables import Base, IdempotencyRecordRow, OrderRow
from tests.fakes import NOW, STRANGER, WRITER, FakeCatalog, FixedClock, RecordingAudit

pytestmark = pytest.mark.integration

_ANSWER = RecordedResponse(201, b'{"id":"1"}')


def _claim(key: str = "key-1", fingerprint: str = "f1") -> IdempotencyClaim:
    return IdempotencyClaim(WRITER.tenant_id, WRITER.subject, "order.create", key, fingerprint)


def _order(order_id: OrderId | None = None) -> Order:
    identifier = order_id or OrderId(uuid7())
    return Order(identifier, WRITER.tenant_id, Sku("sku-1"), Money(1999, "USD"), NOW)


async def _count(sessions: Sessions, table: type[Base]) -> int:
    async with sessions() as session:
        return await session.scalar(select(func.count()).select_from(table)) or 0


@pytest.mark.asyncio
async def test_order_round_trips_for_its_tenant_only(sessions: Sessions) -> None:
    repository, order = PostgresOrderRepository(sessions, FixedClock()), _order()

    await repository.add(order, _claim(), _ANSWER)

    assert await repository.get(WRITER.tenant_id, order.id) == order
    assert await repository.get(STRANGER.tenant_id, order.id) is None
    assert await repository.list_newest(STRANGER.tenant_id, after=None, limit=10) == []


@pytest.mark.asyncio
async def test_pages_are_stable_while_orders_arrive(sessions: Sessions) -> None:
    repository = PostgresOrderRepository(sessions, FixedClock())
    orders = [_order() for _ in range(3)]
    for number, order in enumerate(orders):
        await repository.add(order, _claim(f"key-{number}"), _ANSWER)

    first = await repository.list_newest(WRITER.tenant_id, after=None, limit=2)
    await repository.add(_order(), _claim("later"), _ANSWER)
    second = await repository.list_newest(WRITER.tenant_id, after=first[-1].id, limit=2)

    assert first + second == orders[::-1]


@pytest.mark.asyncio
async def test_replay_mismatch_and_expiry(sessions: Sessions) -> None:
    clock = FixedClock()
    repository = PostgresOrderRepository(sessions, clock)
    await repository.add(_order(), _claim(), _ANSWER)

    replay = await repository.add(_order(), _claim(), RecordedResponse(201, b"other"))
    assert (replay.body, replay.replayed) == (_ANSWER.body, True)
    with pytest.raises(IdempotencyMismatchError):
        await repository.add(_order(), _claim(fingerprint="f2"), _ANSWER)
    assert await _count(sessions, OrderRow) == 1

    clock.value += timedelta(hours=24)
    renewed = await repository.add(_order(), _claim(fingerprint="f2"), _ANSWER)
    assert not renewed.replayed
    assert await _count(sessions, OrderRow) == 2


@pytest.mark.asyncio
async def test_claim_in_progress_is_reported_without_waiting(sessions: Sessions) -> None:
    repository = PostgresOrderRepository(sessions, FixedClock())

    async with transaction(sessions) as first:
        await idempotency.lock_claim(first, _claim())
        with pytest.raises(IdempotencyInProgressError):
            await repository.add(_order(), _claim(), _ANSWER)

    assert not (await repository.add(_order(), _claim(), _ANSWER)).replayed


@pytest.mark.asyncio
async def test_concurrent_requests_have_one_effect(sessions: Sessions) -> None:
    repository = PostgresOrderRepository(sessions, FixedClock())
    service = OrderService(repository, FakeCatalog(), FixedClock(), RecordingAudit())

    results = await asyncio.gather(
        *(service.create(WRITER, Sku("sku-1"), _claim(), lambda _order: _ANSWER) for _ in range(5)),
        return_exceptions=True,
    )

    created = [r for r in results if isinstance(r, RecordedResponse) and not r.replayed]
    failures = [r for r in results if isinstance(r, BaseException)]
    assert len(created) == 1
    assert all(isinstance(failure, IdempotencyInProgressError) for failure in failures)
    assert await _count(sessions, OrderRow) == 1


@pytest.mark.asyncio
async def test_failed_write_releases_the_claim(sessions: Sessions) -> None:
    repository, order = PostgresOrderRepository(sessions, FixedClock()), _order()
    await repository.add(order, _claim("first"), _ANSWER)

    with pytest.raises(IntegrityError) as failure:
        await repository.add(_order(order.id), _claim("second"), _ANSWER)

    assert "sku-1" not in str(failure.value)  # parameters stay out of logs
    assert await _count(sessions, IdempotencyRecordRow) == 1
    assert not (await repository.add(_order(), _claim("second"), _ANSWER)).replayed


@pytest.mark.asyncio
async def test_cancelled_write_releases_the_claim(sessions: Sessions) -> None:
    repository = PostgresOrderRepository(sessions, FixedClock())
    locked, never = asyncio.Event(), asyncio.Event()

    async def interrupted() -> None:
        async with transaction(sessions) as session:
            await idempotency.lock_claim(session, _claim())
            await idempotency.store(session, _claim(), _ANSWER, NOW)
            await session.flush()
            locked.set()
            await never.wait()

    task = asyncio.create_task(interrupted())
    await locked.wait()
    task.cancel()
    with pytest.raises(asyncio.CancelledError):
        await task

    assert not (await repository.add(_order(), _claim(), _ANSWER)).replayed


@pytest.mark.asyncio
async def test_retention_deletes_only_expired_records_in_batches(sessions: Sessions) -> None:
    clock = FixedClock()
    repository = PostgresOrderRepository(sessions, clock)
    for number in range(3):
        await repository.add(_order(), _claim(f"old-{number}"), _ANSWER)
    clock.value += timedelta(hours=24)
    await repository.add(_order(), _claim("live"), _ANSWER)
    retention = IdempotencyRetention(sessions, clock.now, batch_size=2)

    assert [await retention.purge_batch(), await retention.purge_batch()] == [True, False]
    assert await _count(sessions, IdempotencyRecordRow) == 1


@pytest.mark.asyncio
async def test_lost_database_is_one_known_failure(engine: AsyncEngine) -> None:
    unreachable = create_engine(
        "postgresql://app@127.0.0.1:1/app", pool_size=1, application_name="t"
    )
    repository = PostgresOrderRepository(create_sessions(unreachable), FixedClock())

    with pytest.raises(DependencyUnavailableError):
        await repository.get(WRITER.tenant_id, _order().id)

    async with engine.connect() as connection:  # a healthy pool is not affected
        assert await connection.scalar(select(1)) == 1
