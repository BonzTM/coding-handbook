"""Explicit HTTP wire contracts."""

import base64
import binascii
from datetime import datetime
from uuid import UUID

from pydantic import BaseModel, ConfigDict, Field
from pydantic.alias_generators import to_camel

from exampleservice.core.models import Order, OrderId, OrderPage

_UUID_BYTES = 16


class WireModel(BaseModel):
    """`snake_case` in Python, `camelCase` in JSON."""

    model_config = ConfigDict(alias_generator=to_camel, validate_by_name=True)


class CreateOrderRequest(WireModel):
    """Strict inbound command. An unknown property is an error."""

    model_config = ConfigDict(extra="forbid", strict=True)

    # The first character cannot be a dot, so a SKU is never a `..` path segment.
    sku: str = Field(max_length=64, pattern=r"^[A-Za-z0-9][A-Za-z0-9._-]*$")


class MoneyBody(WireModel):
    """Integer minor units."""

    amount_minor: int
    currency: str


class OrderBody(WireModel):
    """Stable outbound order representation."""

    id: UUID
    sku: str
    price: MoneyBody
    created_at: datetime


class OrderPageBody(WireModel):
    """One page. `nextCursor` is null on the last page."""

    items: list[OrderBody]
    next_cursor: str | None


def to_order_body(order: Order) -> OrderBody:
    """Map one domain snapshot into the public shape."""
    return OrderBody(
        id=order.id,
        sku=order.sku,
        price=MoneyBody(amount_minor=order.price.amount_minor, currency=order.price.currency),
        created_at=order.created_at,
    )


def to_page_body(page: OrderPage) -> OrderPageBody:
    """Map one page into the public shape."""
    return OrderPageBody(
        items=[to_order_body(order) for order in page.items],
        next_cursor=None if page.next_after is None else encode_cursor(page.next_after),
    )


def encode_cursor(order_id: OrderId) -> str:
    """Make an opaque cursor."""
    return base64.urlsafe_b64encode(order_id.bytes).decode().rstrip("=")


def decode_cursor(cursor: str) -> OrderId:
    """Parse a cursor. Raise ValueError when this service did not make it."""
    try:
        raw = base64.b64decode(cursor + "==", altchars=b"-_", validate=True)
    except binascii.Error as error:
        raise ValueError("not a cursor") from error
    if len(raw) != _UUID_BYTES:
        raise ValueError("not a cursor")
    return OrderId(UUID(bytes=raw))
