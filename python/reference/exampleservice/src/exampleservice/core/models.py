"""Orders domain values."""

from dataclasses import dataclass
from datetime import UTC, datetime
from typing import NewType
from uuid import UUID

from exampleservice.core.identity import TenantId

OrderId = NewType("OrderId", UUID)
Sku = NewType("Sku", str)
_CURRENCY_CODE_LENGTH = 3


@dataclass(frozen=True, slots=True)
class Money:
    """Non-negative amount in integer minor units."""

    amount_minor: int
    currency: str

    def __post_init__(self) -> None:
        if self.amount_minor < 0:
            raise ValueError("amount_minor must be non-negative")
        if len(self.currency) != _CURRENCY_CODE_LENGTH or not self.currency.isupper():
            raise ValueError("currency must be a three-letter uppercase code")


@dataclass(frozen=True, slots=True)
class Order:
    """Immutable order snapshot."""

    id: OrderId
    tenant_id: TenantId
    sku: Sku
    price: Money
    created_at: datetime

    def __post_init__(self) -> None:
        if self.created_at.utcoffset() != UTC.utcoffset(None):
            raise ValueError("created_at must be UTC")


@dataclass(frozen=True, slots=True)
class OrderPage:
    """One page, newest first. `next_after` is None on the last page."""

    items: tuple[Order, ...]
    next_after: OrderId | None


@dataclass(frozen=True, slots=True)
class IdempotencyClaim:
    """One attempt of one caller to do an operation at most once."""

    tenant_id: TenantId
    subject: str
    operation: str
    key: str
    fingerprint: str


@dataclass(frozen=True, slots=True)
class RecordedResponse:
    """The answer that every retry of one claim receives."""

    status: int
    body: bytes
    replayed: bool = False
