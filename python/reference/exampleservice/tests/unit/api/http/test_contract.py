"""The shared HTTP contract, checked against the platform fixtures."""

import asyncio
import json
from collections.abc import AsyncIterator
from http import HTTPStatus

import httpx2
import pytest

from exampleservice.core.errors import DependencyUnavailableError
from tests.conftest import Harness
from tests.platform_fixtures import load, shape

_JSON = {"content-type": "application/json"}


async def _create(http: Harness, key: str = "key-1", **json_body: object) -> httpx2.Response:
    body = json_body or {"sku": "sku-1"}
    return await http.client.post("/orders", headers={"Idempotency-Key": key}, json=body)


def _assert_problem(response: httpx2.Response, status: int, code: str) -> None:
    body = response.json()
    assert (response.status_code, body["code"]) == (status, code)
    assert response.headers["content-type"] == "application/problem+json"
    assert body["type"] == f"/problems/{code.replace('_', '-')}"
    assert body["requestId"] == response.headers["x-request-id"]
    assert response.headers["x-content-type-options"] == "nosniff"
    assert response.headers["referrer-policy"] == "no-referrer"


@pytest.mark.asyncio
async def test_created_order_has_the_exact_wire_shape(http: Harness) -> None:
    response = await _create(http)

    (order,) = http.repository.orders.values()
    assert response.status_code == HTTPStatus.CREATED
    assert response.headers["cache-control"] == "no-store"
    assert response.json() == {
        "id": str(order.id),
        "sku": "sku-1",
        "price": {"amountMinor": 1999, "currency": "USD"},
        "createdAt": "2026-01-02T03:04:05Z",
    }
    assert (await http.client.get(f"/orders/{order.id}")).json() == response.json()


@pytest.mark.asyncio
async def test_replay_is_byte_identical_and_marked(http: Harness) -> None:
    first = await _create(http)
    second = await _create(http)

    assert second.content == first.content
    assert second.status_code == first.status_code
    assert "idempotency-replayed" not in first.headers
    assert second.headers["idempotency-replayed"] == "true"
    _assert_problem(await _create(http, sku="other"), 422, "idempotency_key_reused")


@pytest.mark.asyncio
async def test_list_matches_the_page_fixture_and_clamps_size(http: Harness) -> None:
    for number in range(3):
        await _create(http, key=f"key-{number}")

    first = (await http.client.get("/orders", params={"pageSize": 2})).json()
    query = {"pageSize": 1000, "cursor": first["nextCursor"]}
    last = (await http.client.get("/orders", params=query)).json()

    fixture = load("page.json")
    assert last.keys() == fixture.keys()
    assert fixture["items"][0].keys() <= last["items"][0].keys()
    assert isinstance(first["nextCursor"], str)
    assert last["nextCursor"] is None
    assert [len(first["items"]), len(last["items"])] == [2, 1]


@pytest.mark.asyncio
async def test_validation_failure_matches_the_fixture(http: Harness) -> None:
    response = await _create(http, sku=1, extra=True)

    _assert_problem(response, 400, "validation_failed")
    assert shape(response.json()) == shape(load("problem-validation.json"))
    assert {(item["field"], item["code"]) for item in response.json()["errors"]} == {
        ("sku", "invalid_type"),
        ("extra", "unknown_field"),
    }


@pytest.mark.parametrize(
    ("body", "field_code"),
    [
        ({}, "required"),
        ({"sku": ""}, "invalid_format"),
        ({"sku": ".."}, "invalid_format"),
        ({"sku": "a" * 65}, "too_long"),
    ],
)
@pytest.mark.asyncio
async def test_field_codes_are_translated(
    http: Harness, body: dict[str, object], field_code: str
) -> None:
    response = await http.client.post("/orders", headers={"Idempotency-Key": "k"}, json=body)

    assert [item["code"] for item in response.json()["errors"]] == [field_code]


@pytest.mark.parametrize(
    ("method", "path", "status", "code"),
    [
        ("GET", "/absent", 404, "not_found"),
        ("GET", "/orders/0197a1b2-0000-7000-8000-000000000001", 404, "not_found"),
        ("DELETE", "/orders", 405, "method_not_allowed"),
        ("GET", "/orders/not-a-uuid", 400, "validation_failed"),
        ("GET", "/orders?pageSize=0", 400, "validation_failed"),
        ("GET", "/orders?pageSize=x", 400, "validation_failed"),
        ("GET", "/orders?cursor=!!", 400, "validation_failed"),
        ("GET", "/orders?cursor=YQ", 400, "validation_failed"),
    ],
)
@pytest.mark.asyncio
async def test_routing_and_query_failures_are_problems(
    http: Harness, method: str, path: str, status: int, code: str
) -> None:
    response = await http.client.request(method, path)

    _assert_problem(response, status, code)
    assert ("allow" in response.headers) == (status == HTTPStatus.METHOD_NOT_ALLOWED)
    if "errors" not in response.json():
        assert shape(response.json()) == shape(load("problem.json"))


@pytest.mark.parametrize(
    ("headers", "content", "status", "code"),
    [
        (_JSON, b"{", 400, "malformed_request"),
        (_JSON, b'{"sku":"\xff"}', 400, "malformed_request"),
        ({"content-type": "text/plain"}, b"sku-1", 415, "unsupported_media_type"),
        (_JSON, json.dumps({"sku": "a" * 2000}).encode(), 413, "payload_too_large"),
    ],
)
@pytest.mark.asyncio
async def test_unreadable_bodies_are_problems(
    http: Harness, headers: dict[str, str], content: bytes, status: int, code: str
) -> None:
    sent = {**headers, "Idempotency-Key": "k"}
    _assert_problem(await http.client.post("/orders", headers=sent, content=content), status, code)


@pytest.mark.asyncio
async def test_undeclared_oversized_body_stops_at_the_limit(http: Harness) -> None:
    chunks_sent = 0

    async def body() -> AsyncIterator[bytes]:
        nonlocal chunks_sent
        for _ in range(64):  # finite, so that a broken limit fails and does not fill memory
            chunks_sent += 1
            yield b"a" * 512

    response = await http.client.post("/orders", headers=_JSON, content=body())

    _assert_problem(response, 413, "payload_too_large")
    assert chunks_sent <= 4


@pytest.mark.parametrize("key", [None, "", "k" * 129, '"quoted"', "a b"])
@pytest.mark.asyncio
async def test_invalid_idempotency_keys_are_rejected(http: Harness, key: str | None) -> None:
    headers = {} if key is None else {"Idempotency-Key": key}
    response = await http.client.post("/orders", headers=headers, json={"sku": "sku-1"})

    _assert_problem(response, 400, "idempotency_key_invalid")


@pytest.mark.asyncio
async def test_unhandled_error_keeps_its_request_id_and_hides_its_text(
    http: Harness, caplog: pytest.LogCaptureFixture
) -> None:
    http.catalog.failure = RuntimeError("internal text")
    sent = {"X-Request-Id": "request-9", "Idempotency-Key": "k"}
    response = await http.client.post("/orders", headers=sent, json={"sku": "sku-1"})

    _assert_problem(response, 500, "internal_error")
    assert response.headers["x-request-id"] == "request-9"
    assert "internal text" not in response.text
    assert [record.message for record in caplog.records if record.exc_info] == [
        "unhandled request failure"
    ]


@pytest.mark.asyncio
async def test_unavailable_dependency_is_503_and_can_be_retried(
    http: Harness, caplog: pytest.LogCaptureFixture
) -> None:
    http.catalog.failure = DependencyUnavailableError("catalog")
    _assert_problem(await _create(http), 503, "dependency_unavailable")
    assert [record.message for record in caplog.records if record.exc_info] == [
        "dependency unavailable"
    ]

    http.catalog.failure = None
    assert (await _create(http)).status_code == HTTPStatus.CREATED


@pytest.mark.asyncio
async def test_late_work_is_cancelled_with_504(
    http: Harness, monkeypatch: pytest.MonkeyPatch
) -> None:
    never = asyncio.Event()

    async def hang(_sku: str) -> None:
        await never.wait()

    monkeypatch.setattr(http.catalog, "price_for", hang)
    _assert_problem(await _create(http), 504, "deadline_exceeded")


@pytest.mark.parametrize("supplied", ["bad id", "x" * 65, ""])
@pytest.mark.asyncio
async def test_bad_request_ids_are_replaced(http: Harness, supplied: str) -> None:
    response = await http.client.get("/orders", headers={"X-Request-Id": supplied})

    assert response.headers["x-request-id"] not in {supplied, ""}
