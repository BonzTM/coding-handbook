"""One key names one request: its path, its query and its body."""

from uuid import uuid7

import httpx2
import pytest
from fastapi import FastAPI, Request

from exampleservice.api.http.dto import RequestModel
from exampleservice.api.http.idempotency import build_claim
from exampleservice.api.http.problems import install_exception_handlers
from exampleservice.core.models import Money, Order, OrderId, RecordedResponse, Sku
from tests.fakes import NOW, WRITER, MemoryOrderRepository


class CopyRequest(RequestModel):
    """The body of a write below a path value."""

    note: str
    count: int


async def _copy(client: httpx2.AsyncClient, address: str, body: str) -> tuple[int, str]:
    response = await client.post(
        address, content=body, headers={"content-type": "application/json"}
    )
    return response.status_code, response.json().get("code", response.json().get("copied"))


@pytest.mark.asyncio
async def test_same_key_for_another_path_query_or_body_is_a_conflict() -> None:
    app, repository = FastAPI(), MemoryOrderRepository()
    install_exception_handlers(app)

    @app.post("/orders/{number}/copies")
    async def copy_order(number: int, command: CopyRequest, request: Request) -> dict[str, str]:
        claim = build_claim(request, "order.copy", "key-1", WRITER, command)
        recorded = await repository.find_recorded(claim)
        if recorded is None:
            order = Order(OrderId(uuid7()), WRITER.tenant_id, Sku("s"), Money(1, "USD"), NOW)
            recorded = await repository.add(order, claim, RecordedResponse(201, b"%d" % number))
        return {"copied": recorded.body.decode()}

    body = '{"note":"a","count":2}'
    transport = httpx2.ASGITransport(app=app)
    async with httpx2.AsyncClient(transport=transport, base_url="http://service") as client:
        assert await _copy(client, "/orders/1/copies?mode=full&x=1", body) == (200, "1")
        same = '{ "count": 2, "note": "a" }'
        assert await _copy(client, "/orders/1/copies?x=1&mode=full", same) == (200, "1")

        conflict = (422, "idempotency_key_reused")
        assert await _copy(client, "/orders/2/copies?mode=full&x=1", body) == conflict
        assert await _copy(client, "/orders/1/copies?mode=part&x=1", body) == conflict
        assert await _copy(client, "/orders/1/copies?mode=full&x=1", same.replace("2", "3")) == (
            conflict
        )
