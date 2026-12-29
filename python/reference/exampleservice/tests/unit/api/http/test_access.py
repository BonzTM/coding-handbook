"""Authentication, roles, tenancy, probes and overload at the HTTP boundary."""

import asyncio

import httpx2
import pytest
from starlette.types import Receive, Scope, Send

from exampleservice.api.http.middleware import AdmissionMiddleware
from exampleservice.core.audit import AuditResult
from tests.conftest import Harness


@pytest.mark.parametrize(
    "authorization", [None, "Bearer", "Bearer unknown", "Basic writer", "writer"]
)
@pytest.mark.asyncio
async def test_missing_or_invalid_token_is_401_and_audited(
    http: Harness, authorization: str | None
) -> None:
    del http.client.headers["authorization"]
    headers = {} if authorization is None else {"Authorization": authorization}

    # A malformed body proves that the check runs before the framework parses it.
    response = await http.client.post("/orders", headers=headers, content=b"{")

    assert response.status_code == 401
    assert response.json()["code"] == "unauthenticated"
    assert response.headers["www-authenticate"] == "Bearer"
    assert [(e.action, e.result) for e in http.audit.events] == [
        ("authenticate", AuditResult.FAILURE)
    ]


@pytest.mark.asyncio
async def test_missing_role_is_403_with_one_audit_event(http: Harness) -> None:
    headers = {"Authorization": "Bearer reader", "Idempotency-Key": "k"}
    response = await http.client.post("/orders", headers=headers, json={"sku": "sku-1"})

    assert (response.status_code, response.json()["code"]) == (403, "forbidden")
    assert [event.result for event in http.audit.events] == [AuditResult.DENIED]


@pytest.mark.asyncio
async def test_other_tenants_neither_read_nor_replay(http: Harness) -> None:
    key = {"Idempotency-Key": "shared"}
    created = await http.client.post("/orders", headers=key, json={"sku": "sku-1"})
    other = {"Authorization": "Bearer stranger"}

    read = await http.client.get(f"/orders/{created.json()['id']}", headers=other)
    write = await http.client.post("/orders", headers={**key, **other}, json={"sku": "sku-1"})

    assert read.status_code == 404
    assert write.status_code == 201
    assert write.json()["id"] != created.json()["id"]


@pytest.mark.asyncio
async def test_probes_need_no_token_and_follow_the_lifecycle(http: Harness) -> None:
    del http.client.headers["authorization"]

    async def statuses() -> list[int]:
        return [(await http.client.get(path)).status_code for path in ("/livez", "/readyz")]

    assert await statuses() == [200, 200]
    http.lifecycle.begin_drain()
    assert await statuses() == [200, 503]
    http.lifecycle.fail()
    assert await statuses() == [503, 503]


@pytest.mark.asyncio
async def test_overload_is_a_problem_but_probes_pass() -> None:
    entered, release = asyncio.Event(), asyncio.Event()

    async def app(scope: Scope, _receive: Receive, send: Send) -> None:
        if scope["path"] == "/slow":
            entered.set()
            await release.wait()
        await send({"type": "http.response.start", "status": 200, "headers": []})
        await send({"type": "http.response.body", "body": b""})

    transport = httpx2.ASGITransport(app=AdmissionMiddleware(app, limit=1))
    async with (
        httpx2.AsyncClient(transport=transport, base_url="http://service") as client,
        asyncio.TaskGroup() as tasks,
    ):
        slow = tasks.create_task(client.get("/slow"))
        await entered.wait()
        shed, probe = await client.get("/orders"), await client.get("/livez")
        release.set()

    assert (shed.status_code, shed.json()["code"]) == (503, "overloaded")
    assert shed.headers["retry-after"] == "1"
    assert probe.status_code == 200
    assert slow.result().status_code == 200
