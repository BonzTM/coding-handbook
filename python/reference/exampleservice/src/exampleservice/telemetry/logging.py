"""One JSON log format for our code, the web server and libraries.

Field names: platform/operations.md, "Logs".
"""

import json
import logging
import logging.config
import re
import traceback
from collections.abc import Iterator
from datetime import UTC, datetime
from typing import override

from opentelemetry import trace

from exampleservice import __version__
from exampleservice.config import Settings
from exampleservice.context import request_id

AUDIT_LOGGER = "audit"
_LEVELS = {"WARNING": "warn", "CRITICAL": "error"}
_STANDARD_ATTRIBUTES = frozenset(vars(logging.makeLogRecord({}))) | {
    "message",
    "asctime",
    "color_message",  # uvicorn adds a second copy of the text for terminals
}
_QUERY_STRING = re.compile(r"(https?://[^\s?'\"]+)\?[^\s'\"]*")
_MAX_MESSAGE_LENGTH = 500
type Scalar = str | int | float | bool | None


class JsonFormatter(logging.Formatter):
    """Serialize one record. Extra fields must be scalars, so no object leaks its repr."""

    def __init__(self, service: str, environment: str) -> None:
        super().__init__()
        self._static = {
            "service": service,
            "version": __version__,
            "environment": environment,
        }

    @override
    def format(self, record: logging.LogRecord) -> str:
        """Render one JSON object on one line."""
        payload: dict[str, Scalar] = {
            "timestamp": _timestamp(record.created),
            "level": _LEVELS.get(record.levelname, record.levelname.lower()),
            "message": record.getMessage(),
            **self._static,
            "logger": record.name,
            **_correlation(),
            **_extra(record),
            **_error(record),
        }
        return json.dumps(payload, separators=(",", ":"), ensure_ascii=False)


def configure_logging(settings: Settings) -> None:
    """Configure the process logging graph once at composition."""
    level = "WARNING" if settings.log_level == "warn" else settings.log_level.upper()
    logging.config.dictConfig(
        {
            "version": 1,
            "disable_existing_loggers": False,
            "formatters": {
                "json": {
                    "()": JsonFormatter,
                    "service": settings.otel_service_name,
                    "environment": settings.app_env,
                }
            },
            "handlers": {
                "stdout": {
                    "class": "logging.StreamHandler",
                    "stream": "ext://sys.stdout",
                    "formatter": "json",
                }
            },
            "root": {"handlers": ["stdout"], "level": level},
            "loggers": {
                # At INFO the client logs each full URL, with its query string.
                "httpx2": {"level": "WARNING"},
                # LOG_LEVEL must not silence audit records.
                AUDIT_LOGGER: {"handlers": ["stdout"], "level": "INFO", "propagate": False},
            },
        }
    )
    logging.captureWarnings(capture=True)


def _timestamp(created: float) -> str:
    instant = datetime.fromtimestamp(created, UTC)
    return instant.isoformat(timespec="milliseconds").replace("+00:00", "Z")


def _correlation() -> dict[str, Scalar]:
    fields: dict[str, Scalar] = {}
    current = request_id.get()
    if current is not None:
        fields["request_id"] = current
    span = trace.get_current_span().get_span_context()
    if span.is_valid:
        fields["trace_id"] = trace.format_trace_id(span.trace_id)
        fields["span_id"] = trace.format_span_id(span.span_id)
    return fields


def _extra(record: logging.LogRecord) -> dict[str, Scalar]:
    return {
        name: value if isinstance(value, str | int | float | bool | None) else type(value).__name__
        for name, value in vars(record).items()
        if name not in _STANDARD_ATTRIBUTES
    }


def _error(record: logging.LogRecord) -> dict[str, Scalar]:
    if not record.exc_info or record.exc_info[1] is None:
        return {}
    error = record.exc_info[1]
    return {
        "error_type": type(error).__name__,
        "error_message": _message(error),
        "error_stack": "".join(_stack(error, set())),
    }


def _message(error: BaseException) -> str:
    """Keep the first line, without a query string. Pydantic puts the input on the next one.

    A database error quotes data even on its first line, so only its code is kept.
    """
    database_code = _database_code(error)
    if database_code is not None:
        return database_code
    first_line = str(error).partition("\n")[0]
    return _QUERY_STRING.sub(r"\1", first_line)[:_MAX_MESSAGE_LENGTH]


def _database_code(error: BaseException) -> str | None:
    """Name the SQLSTATE and the constraint. SQLAlchemy wraps the error of the driver twice."""
    adapted = getattr(error, "orig", None)
    layers = (error, adapted, getattr(adapted, "__cause__", None))
    states = [state for layer in layers if (state := getattr(layer, "sqlstate", None))]
    if not states:
        return None
    names = [name for layer in layers if (name := getattr(layer, "constraint_name", None))]
    return f"SQLSTATE {states[0]}" + (f", constraint {names[0]}" if names else "")


def _stack(error: BaseException, seen: set[int]) -> Iterator[str]:
    """Render the chain like Python does, oldest first, but with safe messages."""
    seen.add(id(error))
    earlier = error.__cause__ or (None if error.__suppress_context__ else error.__context__)
    members = error.exceptions if isinstance(error, BaseExceptionGroup) else ()
    if earlier is not None and id(earlier) not in seen:
        yield from _stack(earlier, seen)
    if error.__traceback__ is not None:
        yield "Traceback (most recent call last):\n"
        yield from traceback.format_tb(error.__traceback__)
    yield f"{type(error).__qualname__}: {_message(error)}\n"
    for member in members:
        yield from _stack(member, seen)
