"""One log format, with audit records that LOG_LEVEL cannot silence."""

import asyncio
import json
import logging
import logging.config
from collections.abc import Iterator
from typing import Any

import pytest
from opentelemetry.sdk.trace import TracerProvider

from exampleservice.config import Settings
from exampleservice.context import request_id, source
from exampleservice.core.audit import AuditEvent, AuditResult
from exampleservice.core.models import Order
from exampleservice.telemetry.audit import LogAuditSink
from exampleservice.telemetry.logging import configure_logging
from tests.conftest import Harness
from tests.fakes import WRITER
from tests.platform_fixtures import load, shape


@pytest.fixture(autouse=True)
def restore_logging() -> Iterator[None]:
    """Undo the process-wide configuration."""
    root = logging.getLogger()
    handlers, level = root.handlers[:], root.level
    yield
    logging.captureWarnings(capture=False)
    root.handlers, root.level = handlers, level


def _records(capsys: pytest.CaptureFixture[str]) -> list[dict[str, Any]]:
    return [json.loads(line) for line in capsys.readouterr().out.splitlines()]


@pytest.mark.asyncio
async def test_access_record_matches_the_platform_fixture(
    http: Harness, settings: Settings, capsys: pytest.CaptureFixture[str]
) -> None:
    configure_logging(settings)

    await http.client.get("/orders?cursor=private", headers={"X-Request-Id": "request-1"})
    await http.client.get("/livez")

    (record,) = _records(capsys)
    fixture = load("log-record.json")
    assert shape({name: record.get(name) for name in fixture}) == shape(fixture)
    assert record["timestamp"].endswith("Z")
    assert (record["http_route"], record["http_status"]) == ("/orders", 400)
    assert record["request_id"] == "request-1"
    assert "private" not in json.dumps(record)


@pytest.mark.asyncio
async def test_route_template_replaces_the_identifier(
    http: Harness, settings: Settings, capsys: pytest.CaptureFixture[str]
) -> None:
    configure_logging(settings)

    await http.client.get("/orders/0197a1b2-0000-7000-8000-000000000001")

    assert _records(capsys)[0]["http_route"] == "/orders/{id}"


def test_library_records_use_the_same_format(
    settings: Settings, capsys: pytest.CaptureFixture[str]
) -> None:
    configure_logging(settings)

    logging.getLogger("uvicorn.error").warning("Started %d", 7, extra={"color_message": "x"})

    (record,) = _records(capsys)
    assert (record["level"], record["message"]) == ("warn", "Started 7")
    assert record["service"] == "exampleservice"
    assert record["environment"] == "test"
    assert "color_message" not in record


def test_audit_survives_the_highest_log_level(
    settings: Settings, capsys: pytest.CaptureFixture[str]
) -> None:
    configure_logging(settings.model_copy(update={"log_level": "error"}))

    logging.getLogger("exampleservice").warning("silenced")
    with request_id.set("request-1"), source.set("203.0.113.7"):
        LogAuditSink().record(AuditEvent("order.create", "order-1", AuditResult.SUCCESS, WRITER))
    LogAuditSink().record(AuditEvent("authenticate", "access-token", AuditResult.FAILURE))

    success, failure = _records(capsys)
    expected = {
        "stream": "audit",
        "source": "203.0.113.7",
        "actor": "user-1",
        "tenant": "tenant-1",
        "action": "order.create",
        "resource": "order-1",
        "result": "success",
        "request_id": "request-1",
    }
    assert expected.items() <= success.items()
    assert (failure["actor"], failure["result"]) == (None, "failure")


def test_error_and_trace_fields_are_separate(
    settings: Settings, capsys: pytest.CaptureFixture[str]
) -> None:
    configure_logging(settings)
    tracer = TracerProvider().get_tracer("test")

    with tracer.start_as_current_span("work", record_exception=False):
        try:
            raise ValueError("reason")
        except ValueError:
            logging.getLogger("exampleservice").exception("failed", extra={"object": settings})

    (record,) = _records(capsys)
    assert (record["error_type"], record["error_message"]) == ("ValueError", "reason")
    assert "Traceback" in record["error_stack"]
    assert (len(record["trace_id"]), len(record["span_id"])) == (32, 16)
    assert record["object"] == "Settings"


def test_exception_text_keeps_the_first_line_without_the_query_string(
    settings: Settings, capsys: pytest.CaptureFixture[str]
) -> None:
    configure_logging(settings)
    email = "jane@example.org"  # a variable, because a traceback shows the source line

    try:
        try:
            raise ExceptionGroup("tasks", [ValueError(f"check failed\nDETAIL:  row ({email})")])
        except ExceptionGroup as group:
            raise RuntimeError(f"404 for https://c.example.com/v1?email={email}") from group
    except RuntimeError:
        logging.getLogger("exampleservice").exception("failed")

    (record,) = _records(capsys)
    assert record["error_message"] == "404 for https://c.example.com/v1"
    assert "ValueError: check failed\n" in record["error_stack"]
    assert record["error_stack"].index("ValueError") < record["error_stack"].index("RuntimeError")
    assert "jane" not in json.dumps(record)


@pytest.mark.asyncio
async def test_concurrent_requests_keep_their_own_request_id(
    http: Harness, settings: Settings, capsys: pytest.CaptureFixture[str]
) -> None:
    configure_logging(settings)
    both_inside = asyncio.Barrier(2)

    async def wait_for_the_other(*_: object, **__: object) -> list[Order]:
        await both_inside.wait()
        return []

    http.repository.list_newest = wait_for_the_other  # type: ignore[method-assign] # one seam
    paths = ("/orders?pageSize=1", "/orders?pageSize=2")
    async with asyncio.timeout(5):
        answers = await asyncio.gather(
            *(
                http.client.get(path, headers={"X-Request-Id": f"request-{number}"})
                for number, path in enumerate(paths)
            )
        )

    assert [answer.headers["x-request-id"] for answer in answers] == ["request-0", "request-1"]
    assert {record["request_id"] for record in _records(capsys)} == {"request-0", "request-1"}
