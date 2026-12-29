"""Request models behind FastAPI, which validates parsed JSON and not JSON text."""

from enum import StrEnum
from typing import Annotated
from uuid import UUID

import httpx2
import pytest
from fastapi import FastAPI
from pydantic import Field

from exampleservice.api.http.dto import Identifier, Instant, RequestModel
from exampleservice.api.http.problems import install_exception_handlers

_VALID = {
    "itemId": "0197a1b2-0000-7000-8000-000000000001",
    "dueAt": "2026-12-29T10:00:00+01:00",
    "size": "large",
}


class Size(StrEnum):
    """A published value."""

    LARGE = "large"


class ReserveRequest(RequestModel):
    """One field of each type that JSON sends as text."""

    item_id: Identifier
    due_at: Instant
    size: Annotated[Size, Field(strict=False)]


async def _post(body: object) -> httpx2.Response:
    app = FastAPI()
    install_exception_handlers(app)

    @app.post("/")
    async def reserve(request: ReserveRequest) -> list[bool]:
        typed = isinstance(request.item_id, UUID), isinstance(request.size, Size)
        return [*typed, request.due_at.utcoffset() is not None]

    transport = httpx2.ASGITransport(app=app)
    async with httpx2.AsyncClient(transport=transport, base_url="http://service") as client:
        return await client.post("/", json=body)


@pytest.mark.asyncio
async def test_text_forms_become_typed_values() -> None:
    response = await _post(_VALID)

    assert (response.status_code, response.json()) == (200, [True, True, True])


@pytest.mark.parametrize(
    ("change", "code"),
    [
        ({"itemId": 5}, "invalid_type"),
        ({"itemId": "x"}, "invalid_type"),
        ({"dueAt": 1_700_000_000}, "invalid_format"),
        ({"dueAt": "1700000000"}, "invalid_format"),
        ({"dueAt": "2026-12-29T10:00:00"}, "invalid_format"),
        ({"size": "small"}, "not_allowed"),
    ],
)
@pytest.mark.asyncio
async def test_other_forms_are_refused(change: dict[str, object], code: str) -> None:
    response = await _post(_VALID | change)

    assert response.status_code == 400
    assert [error["code"] for error in response.json()["errors"]] == [code]


@pytest.mark.asyncio
async def test_python_name_is_not_a_second_contract() -> None:
    body = {name: value for name, value in _VALID.items() if name != "dueAt"}

    response = await _post(body | {"due_at": _VALID["dueAt"]})

    errors = {error["field"]: error["code"] for error in response.json()["errors"]}
    assert errors == {"dueAt": "required", "due_at": "unknown_field"}
