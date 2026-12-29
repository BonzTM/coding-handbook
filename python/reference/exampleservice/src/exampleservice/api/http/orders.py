"""Thin order endpoints: parse, call one use case, map the result."""

import hashlib
from http import HTTPStatus
from typing import Annotated, Any
from uuid import UUID

from fastapi import APIRouter, Depends, Header, Query, Request, Response
from fastapi.security import HTTPBearer
from pydantic import AfterValidator

from exampleservice.api.http.dto import (
    CreateOrderRequest,
    OrderBody,
    OrderPageBody,
    decode_cursor,
    to_order_body,
    to_page_body,
)
from exampleservice.api.http.problems import ProblemBody
from exampleservice.core.identity import Principal
from exampleservice.core.models import IdempotencyClaim, Order, OrderId, RecordedResponse, Sku
from exampleservice.core.service import OrderService

_MAX_PAGE_SIZE = 100
_PROBLEMS: dict[int | str, dict[str, Any]] = {
    "default": {"model": ProblemBody, "description": "Any failure"}
}


def current_principal(request: Request) -> Principal:
    """Return the caller that AuthenticationMiddleware stored. Fail when it did not run."""
    principal = request.state.principal
    if not isinstance(principal, Principal):
        raise TypeError("the request has no principal")
    return principal


type Caller = Annotated[Principal, Depends(current_principal)]
type IdempotencyKey = Annotated[
    str, Header(alias="Idempotency-Key", pattern=r"^[A-Za-z0-9._:-]{1,128}$")
]
type PageSize = Annotated[int, Query(alias="pageSize", ge=1)]


def _require_cursor(value: str) -> str:
    decode_cursor(value)
    return value


type Cursor = Annotated[str, AfterValidator(_require_cursor)]


def build_orders_router(orders: OrderService) -> APIRouter:
    """Build the routes around one use-case object."""
    # HTTPBearer documents the scheme in OpenAPI. The middleware enforces it.
    router = APIRouter(
        prefix="/orders",
        tags=["orders"],
        responses=_PROBLEMS,
        dependencies=[Depends(HTTPBearer(bearerFormat="JWT", auto_error=False))],
    )

    @router.post(
        "", operation_id="createOrder", status_code=HTTPStatus.CREATED, response_model=OrderBody
    )
    async def create_order(
        command: CreateOrderRequest, caller: Caller, key: IdempotencyKey
    ) -> Response:
        claim = _claim("order.create", key, caller, command)
        recorded = await orders.create(caller, Sku(command.sku), claim, _render_created)
        headers = {"Idempotency-Replayed": "true"} if recorded.replayed else None
        return Response(recorded.body, recorded.status, headers, "application/json")

    @router.get("", operation_id="listOrders")
    async def list_orders(
        caller: Caller, page_size: PageSize = 20, cursor: Cursor | None = None
    ) -> OrderPageBody:
        after = None if cursor is None else decode_cursor(cursor)
        limit = min(page_size, _MAX_PAGE_SIZE)
        return to_page_body(await orders.list_newest(caller, after=after, limit=limit))

    @router.get("/{id}", operation_id="getOrder")
    async def get_order(id: UUID, caller: Caller) -> OrderBody:  # noqa: A002 -- wire name
        return to_order_body(await orders.get(caller, OrderId(id)))

    return router


def _claim(
    operation: str, key: str, caller: Principal, command: CreateOrderRequest
) -> IdempotencyClaim:
    # The parsed command ignores key order and white space, which a retry can change.
    fingerprint = hashlib.sha256(command.model_dump_json(by_alias=True).encode()).hexdigest()
    return IdempotencyClaim(caller.tenant_id, caller.subject, operation, key, fingerprint)


def _render_created(order: Order) -> RecordedResponse:
    body = to_order_body(order).model_dump_json(by_alias=True)
    return RecordedResponse(HTTPStatus.CREATED, body.encode())
