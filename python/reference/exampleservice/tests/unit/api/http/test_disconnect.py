"""Work stops when the client goes away."""

import asyncio
import logging

import pytest
from starlette.types import Message

from tests.conftest import Harness


class Connection:
    """ASGI connection that the test closes."""

    def __init__(self, *messages: Message) -> None:
        self._messages = list(messages)
        self.closed = asyncio.Event()
        self.sent: list[Message] = []

    async def receive(self) -> Message:
        if self._messages:
            return self._messages.pop(0)
        await self.closed.wait()
        return {"type": "http.disconnect"}

    async def send(self, message: Message) -> None:
        self.sent.append(message)


@pytest.mark.parametrize("method", ["GET", "POST"])
@pytest.mark.asyncio
async def test_disconnect_cancels_the_work_and_is_logged_as_499(
    http: Harness, method: str, monkeypatch: pytest.MonkeyPatch, caplog: pytest.LogCaptureFixture
) -> None:
    caplog.set_level(logging.INFO)
    entered, never = asyncio.Event(), asyncio.Event()
    was_cancelled = False

    async def hang(*_: object, **__: object) -> None:
        nonlocal was_cancelled
        entered.set()
        try:
            await never.wait()
        except asyncio.CancelledError:
            was_cancelled = True
            raise

    monkeypatch.setattr(http.catalog, "price_for", hang)
    monkeypatch.setattr(http.repository, "list_newest", hang)
    body = b'{"sku":"sku-1"}' if method == "POST" else b""
    connection = Connection({"type": "http.request", "body": body, "more_body": False})
    headers = [(b"authorization", b"Bearer writer"), (b"idempotency-key", b"k")]
    if body:
        headers += [(b"content-type", b"application/json"), (b"content-length", b"15")]
    scope = {
        "type": "http",
        "asgi": {"version": "3.0"},
        "http_version": "1.1",
        "method": method,
        "scheme": "http",
        "path": "/orders",
        "raw_path": b"/orders",
        "query_string": b"",
        "root_path": "",
        "headers": headers,
        "client": None,
        "server": ("service", 80),
    }

    async with asyncio.timeout(5):
        request = asyncio.create_task(http.app(scope, connection.receive, connection.send))
        await entered.wait()
        connection.closed.set()
        await request

    (record,) = [item for item in caplog.records if item.message == "request completed"]
    assert was_cancelled
    assert connection.sent == []
    assert (vars(record)["http_status"], vars(record)["code"]) == (499, "client_closed_request")
