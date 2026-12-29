"""Idempotency records. Rules: platform/http-contract.md, "Idempotent Writes"."""

from collections.abc import Callable
from datetime import datetime, timedelta

from sqlalchemy import delete, func, select, tuple_
from sqlalchemy.ext.asyncio import AsyncSession

from exampleservice.core.errors import IdempotencyInProgressError, IdempotencyMismatchError
from exampleservice.core.models import IdempotencyClaim, RecordedResponse
from exampleservice.db.engine import Sessions, transaction
from exampleservice.db.tables import IdempotencyRecordRow

RETENTION = timedelta(hours=24)


async def find_recorded(
    session: AsyncSession, claim: IdempotencyClaim, now: datetime
) -> RecordedResponse | None:
    """Return the live answer for this claim."""
    row = await session.get(IdempotencyRecordRow, _identity(claim))
    if row is None or row.expires_at <= now:
        return None
    if row.fingerprint != claim.fingerprint:
        raise IdempotencyMismatchError
    return RecordedResponse(row.status, row.body, replayed=True)


async def lock_claim(session: AsyncSession, claim: IdempotencyClaim) -> None:
    """Hold the claim until this transaction ends. Do not wait for another holder."""
    scope = "\x1f".join(_identity(claim))
    lock = func.pg_try_advisory_xact_lock(func.hashtextextended(scope, 0))
    if not await session.scalar(select(lock)):
        raise IdempotencyInProgressError


async def store(
    session: AsyncSession, claim: IdempotencyClaim, response: RecordedResponse, now: datetime
) -> None:
    """Write the answer. It replaces an expired record of the same claim."""
    await session.merge(
        IdempotencyRecordRow(
            tenant_id=claim.tenant_id,
            subject=claim.subject,
            operation=claim.operation,
            key=claim.key,
            fingerprint=claim.fingerprint,
            status=response.status,
            body=response.body,
            expires_at=now + RETENTION,
        )
    )


class IdempotencyRetention:
    """Delete expired records in bounded batches."""

    def __init__(self, sessions: Sessions, now: Callable[[], datetime], batch_size: int) -> None:
        self._sessions = sessions
        self._now = now
        self._batch_size = batch_size

    async def purge_batch(self) -> bool:
        """Delete one batch. Return True when more records can remain."""
        primary_key = tuple_(*IdempotencyRecordRow.__table__.primary_key)
        expired = (
            select(*IdempotencyRecordRow.__table__.primary_key)
            .where(IdempotencyRecordRow.expires_at <= self._now())
            .limit(self._batch_size)
            .with_for_update(skip_locked=True)
        )
        statement = delete(IdempotencyRecordRow).where(primary_key.in_(expired))
        async with transaction(self._sessions) as session:
            deleted = await session.scalars(statement.returning(IdempotencyRecordRow.key))
            return len(deleted.all()) == self._batch_size


def _identity(claim: IdempotencyClaim) -> tuple[str, str, str, str]:
    return (claim.tenant_id, claim.subject, claim.operation, claim.key)
