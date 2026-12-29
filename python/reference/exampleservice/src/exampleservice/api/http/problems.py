"""The one error format. Codes: platform/http-contract.md, "Errors"."""

import logging
from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from http import HTTPStatus

from fastapi import FastAPI, Request
from fastapi.exceptions import RequestValidationError
from fastapi.responses import JSONResponse
from pydantic import BaseModel, Field
from starlette.exceptions import HTTPException

from exampleservice.context import request_id
from exampleservice.core.errors import (
    DependencyUnavailableError,
    ForbiddenError,
    IdempotencyInProgressError,
    IdempotencyMismatchError,
    OrderNotFoundError,
)

_LOGGER = logging.getLogger(__name__)
MEDIA_TYPE = "application/problem+json"


@dataclass(frozen=True, slots=True)
class Problem:
    """One stable failure class. All text is safe to publish."""

    status: HTTPStatus
    code: str
    detail: str
    headers: Mapping[str, str] | None = None


UNAUTHENTICATED = Problem(
    HTTPStatus.UNAUTHORIZED,
    "unauthenticated",
    "A valid access token is required.",
    {"WWW-Authenticate": "Bearer"},
)
NOT_FOUND = Problem(HTTPStatus.NOT_FOUND, "not_found", "Nothing exists at this address.")
VALIDATION_FAILED = Problem(
    HTTPStatus.BAD_REQUEST, "validation_failed", "One or more fields are invalid."
)
MALFORMED_REQUEST = Problem(
    HTTPStatus.BAD_REQUEST, "malformed_request", "The request body is not valid JSON."
)
IDEMPOTENCY_KEY_INVALID = Problem(
    HTTPStatus.BAD_REQUEST,
    "idempotency_key_invalid",
    "Send an Idempotency-Key of 1 to 128 letters, digits or . _ : - characters.",
)
INTERNAL_ERROR = Problem(
    HTTPStatus.INTERNAL_SERVER_ERROR, "internal_error", "The service failed. Try again later."
)
DEPENDENCY_UNAVAILABLE = Problem(
    HTTPStatus.SERVICE_UNAVAILABLE,
    "dependency_unavailable",
    "A required dependency is unavailable. Try again later.",
    {"Retry-After": "5"},
)
OVERLOADED = Problem(
    HTTPStatus.SERVICE_UNAVAILABLE,
    "overloaded",
    "The service is at its capacity limit. Try again later.",
    {"Retry-After": "1"},
)
DEADLINE_EXCEEDED = Problem(
    HTTPStatus.GATEWAY_TIMEOUT, "deadline_exceeded", "The request took too long."
)

_DOMAIN_PROBLEMS: dict[type[Exception], Problem] = {
    OrderNotFoundError: NOT_FOUND,
    ForbiddenError: Problem(
        HTTPStatus.FORBIDDEN, "forbidden", "The caller does not have the required role."
    ),
    IdempotencyInProgressError: Problem(
        HTTPStatus.CONFLICT,
        "idempotency_in_progress",
        "A request with this Idempotency-Key has not finished.",
        {"Retry-After": "1"},
    ),
    IdempotencyMismatchError: Problem(
        HTTPStatus.UNPROCESSABLE_CONTENT,
        "idempotency_key_reused",
        "This Idempotency-Key was used for a different request.",
    ),
    DependencyUnavailableError: DEPENDENCY_UNAVAILABLE,
}
_FRAMEWORK_PROBLEMS = {
    problem.status: problem
    for problem in (
        MALFORMED_REQUEST,  # FastAPI: wrong encoding, or nested too deeply
        NOT_FOUND,
        Problem(
            HTTPStatus.METHOD_NOT_ALLOWED,
            "method_not_allowed",
            "This address does not support the method.",
        ),
        Problem(
            HTTPStatus.REQUEST_ENTITY_TOO_LARGE,
            "payload_too_large",
            "The request body is over the size limit.",
        ),
        Problem(
            HTTPStatus.UNSUPPORTED_MEDIA_TYPE,
            "unsupported_media_type",
            "Send the body as application/json.",
        ),
    )
}
_FIELD_CODES = {
    "missing": ("required", "This field is required."),
    "extra_forbidden": ("unknown_field", "This field is not supported."),
    "string_too_short": ("too_short", "The value is too short."),
    "string_too_long": ("too_long", "The value is too long."),
    "string_pattern_mismatch": ("invalid_format", "The value has the wrong format."),
    "greater_than_equal": ("out_of_range", "The value is out of range."),
    "less_than_equal": ("out_of_range", "The value is out of range."),
    "enum": ("not_allowed", "The value is not allowed."),
    "literal_error": ("not_allowed", "The value is not allowed."),
}


class FieldError(BaseModel):
    """One invalid field, named as the client sent it."""

    field: str
    code: str
    message: str


class ProblemBody(BaseModel):
    """OpenAPI schema of every failure."""

    type: str
    title: str
    status: int
    detail: str
    code: str
    request_id: str | None = Field(alias="requestId")
    errors: list[FieldError] | None = None


def problem_response(
    problem: Problem,
    *,
    errors: Sequence[FieldError] = (),
    headers: Mapping[str, str] | None = None,
) -> JSONResponse:
    """Render one problem for the current request."""
    body = ProblemBody(
        type=f"/problems/{problem.code.replace('_', '-')}",
        title=problem.code.replace("_", " ").capitalize(),
        status=problem.status,
        detail=problem.detail,
        code=problem.code,
        requestId=request_id.get(),
        errors=list(errors) or None,
    )
    return JSONResponse(
        body.model_dump(by_alias=True, exclude_none=True),
        status_code=problem.status,
        headers={**(problem.headers or {}), **(headers or {})},
        media_type=MEDIA_TYPE,
    )


def install_exception_handlers(app: FastAPI) -> None:
    """Map domain, validation and framework failures. RecoveryMiddleware owns the rest."""
    for error_type in _DOMAIN_PROBLEMS:
        app.add_exception_handler(error_type, _domain_failure)
    app.add_exception_handler(RequestValidationError, _validation_failure)
    app.add_exception_handler(HTTPException, _framework_failure)


async def _domain_failure(_request: Request, error: Exception) -> JSONResponse:
    if isinstance(error, DependencyUnavailableError):
        _LOGGER.warning("dependency unavailable", exc_info=error)
    return problem_response(_DOMAIN_PROBLEMS[type(error)])


async def _framework_failure(_request: Request, error: Exception) -> JSONResponse:
    if not isinstance(error, HTTPException):
        raise error
    status = HTTPStatus(error.status_code)
    unlisted = Problem(status, status.name.lower(), "The request failed.")
    return problem_response(_FRAMEWORK_PROBLEMS.get(status, unlisted), headers=error.headers)


async def _validation_failure(request: Request, error: Exception) -> JSONResponse:
    if not isinstance(error, RequestValidationError):
        raise error
    failures = error.errors()
    if any(item["loc"] == ("body",) for item in failures) and not _has_json_type(request):
        return problem_response(_FRAMEWORK_PROBLEMS[HTTPStatus.UNSUPPORTED_MEDIA_TYPE])
    if any(item["type"] == "json_invalid" for item in failures):
        return problem_response(MALFORMED_REQUEST)
    if any(item["loc"] == ("header", "Idempotency-Key") for item in failures):
        return problem_response(IDEMPOTENCY_KEY_INVALID)
    return problem_response(VALIDATION_FAILED, errors=[_field_error(item) for item in failures])


def _has_json_type(request: Request) -> bool:
    media_type = request.headers.get("content-type", "application/json").partition(";")[0]
    return media_type.strip().lower() == "application/json"


def _field_error(item: Mapping[str, object]) -> FieldError:
    location = item["loc"]
    path = location[1:] if isinstance(location, tuple) else ()
    kind = str(item["type"])
    fallback = (
        ("invalid_type", "The value has the wrong type.")
        if kind.endswith(("_type", "_parsing"))
        else ("invalid_format", "The value has the wrong format.")
    )
    code, message = _FIELD_CODES.get(kind, fallback)
    return FieldError(field=".".join(map(str, path)), code=code, message=message)
