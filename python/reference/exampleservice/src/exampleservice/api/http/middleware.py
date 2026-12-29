"""ASGI middleware in the order of platform/http-contract.md, "Middleware Order".

Starlette runs a handler for `Exception` outside user middleware. RecoveryMiddleware
replaces it, so that a 500 keeps its request ID, headers, access record and metric.
"""

import asyncio
import logging
import re
import time
from http import HTTPStatus
from typing import Protocol
from uuid import uuid7

from starlette.datastructures import Headers, MutableHeaders
from starlette.exceptions import HTTPException
from starlette.types import ASGIApp, Message, Receive, Scope, Send

from exampleservice.api.http.problems import (
    DEADLINE_EXCEEDED,
    DEPENDENCY_UNAVAILABLE,
    INTERNAL_ERROR,
    OVERLOADED,
    UNAUTHENTICATED,
    problem_response,
)
from exampleservice.context import request_id, source
from exampleservice.core.audit import AuditEvent, AuditResult, AuditSink
from exampleservice.core.errors import DependencyUnavailableError, InvalidTokenError
from exampleservice.core.identity import Principal

_LOGGER = logging.getLogger(__name__)
_REQUEST_ID = re.compile(r"[A-Za-z0-9._-]{1,64}")
_SECURITY_HEADERS = {
    "x-content-type-options": "nosniff",
    "referrer-policy": "no-referrer",
    "cache-control": "no-store",
}
_EMPTY_BODY: Message = {"type": "http.request", "body": b"", "more_body": False}
_CLIENT_CLOSED = "exampleservice.client_closed"
PUBLIC_PATHS = frozenset({"/livez", "/readyz"})


class Authenticator(Protocol):
    """Identity behavior that the HTTP boundary needs."""

    async def authenticate(self, token: str | None) -> Principal:
        """Return the caller, or raise InvalidTokenError."""
        ...


class _HttpMiddleware:
    """Skip lifespan and other non-HTTP scopes."""

    def __init__(self, app: ASGIApp) -> None:
        self.app = app

    async def __call__(self, scope: Scope, receive: Receive, send: Send) -> None:
        if scope["type"] == "http":
            await self.handle(scope, receive, send)
        else:
            await self.app(scope, receive, send)

    async def handle(self, scope: Scope, receive: Receive, send: Send) -> None:
        raise NotImplementedError


class EnvelopeMiddleware(_HttpMiddleware):
    """Set the request ID and the client address, and the headers of every response."""

    async def handle(self, scope: Scope, receive: Receive, send: Send) -> None:
        """Scope the request ID to this request."""
        supplied = Headers(scope=scope).get("x-request-id", "")
        current = supplied if _REQUEST_ID.fullmatch(supplied) else str(uuid7())

        async def send_with_headers(message: Message) -> None:
            if message["type"] == "http.response.start":
                headers = MutableHeaders(scope=message)
                headers["x-request-id"] = current
                headers.update(_SECURITY_HEADERS)
            await send(message)

        client = scope.get("client")
        with request_id.set(current), source.set(client[0] if client else None):
            await self.app(scope, receive, send_with_headers)


class AccessLogMiddleware(_HttpMiddleware):
    """Write one record per request. Never log the raw path, query, body or token."""

    async def handle(self, scope: Scope, receive: Receive, send: Send) -> None:
        """Log after the response, or after the client went away."""
        if scope["path"] in PUBLIC_PATHS:
            await self.app(scope, receive, send)
            return
        started = time.perf_counter()
        status = int(HTTPStatus.SERVICE_UNAVAILABLE)  # shutdown can cancel a late request

        async def send_and_observe(message: Message) -> None:
            nonlocal status
            if message["type"] == "http.response.start":
                status = message["status"]
            await send(message)

        try:
            await self.app(scope, receive, send_and_observe)
        finally:
            fields = {
                "http_method": scope["method"],
                "http_route": getattr(scope.get("route"), "path", None),
                "http_status": status,
                "duration_ms": round((time.perf_counter() - started) * 1000, 3),
            }
            if scope.get(_CLIENT_CLOSED):
                fields |= {"http_status": 499, "code": "client_closed_request"}
            _LOGGER.info("request completed", extra=fields)


class DisconnectMiddleware(_HttpMiddleware):
    """Cancel work when the client goes away. Uvicorn lets the request run on."""

    async def handle(self, scope: Scope, receive: Receive, send: Send) -> None:
        """Watch the connection after the last body message."""
        headers = Headers(scope=scope)
        body_ended = asyncio.Event()
        if "transfer-encoding" not in headers and headers.get("content-length", "0") == "0":
            body_ended.set()
        unread = [_EMPTY_BODY] if body_ended.is_set() else []

        async def receive_and_observe() -> Message:
            if unread:
                return unread.pop()  # the watcher took the real one
            message = await receive()
            if message["type"] == "http.request" and not message.get("more_body", False):
                body_ended.set()
            return message

        async def expire_on_disconnect(limit: asyncio.Timeout) -> None:
            await body_ended.wait()
            while (await receive())["type"] == "http.request":
                pass
            limit.reschedule(asyncio.get_running_loop().time())

        try:
            async with asyncio.timeout(None) as limit, asyncio.TaskGroup() as tasks:
                watcher = tasks.create_task(expire_on_disconnect(limit))
                try:
                    await self.app(scope, receive_and_observe, send)
                finally:
                    watcher.cancel()
        except TimeoutError:
            if not limit.expired():
                raise
            scope[_CLIENT_CLOSED] = True


class RecoveryMiddleware(_HttpMiddleware):
    """Turn an unhandled error into one log record and an opaque 500."""

    async def handle(self, scope: Scope, receive: Receive, send: Send) -> None:
        """Answer when the response has not started. Otherwise break the connection."""
        has_started = False

        async def send_and_observe(message: Message) -> None:
            nonlocal has_started
            has_started = has_started or message["type"] == "http.response.start"
            await send(message)

        try:
            await self.app(scope, receive, send_and_observe)
        except Exception:
            _LOGGER.exception("unhandled request failure")
            if has_started:
                raise
            await problem_response(INTERNAL_ERROR)(scope, receive, send)


class AdmissionMiddleware(_HttpMiddleware):
    """Shed load before work starts. Uvicorn's own limit answers in plain text."""

    def __init__(self, app: ASGIApp, limit: int) -> None:
        super().__init__(app)
        self._limit = limit
        self._active = 0

    async def handle(self, scope: Scope, receive: Receive, send: Send) -> None:
        """Probes are always admitted, so that overload does not cause restarts."""
        if self._active >= self._limit and scope["path"] not in PUBLIC_PATHS:
            await problem_response(OVERLOADED)(scope, receive, send)
            return
        self._active += 1
        try:
            await self.app(scope, receive, send)
        finally:
            self._active -= 1


class BodyLimitMiddleware(_HttpMiddleware):
    """Stop reading a body at the limit. The exception handlers turn this into a 413.

    FastAPI's `max_body_size` answers in plain text, outside this stack.
    """

    def __init__(self, app: ASGIApp, max_bytes: int) -> None:
        super().__init__(app)
        self._max_bytes = max_bytes

    async def handle(self, scope: Scope, receive: Receive, send: Send) -> None:
        """Count received bytes. Never trust Content-Length alone."""
        declared = Headers(scope=scope).get("content-length", "")
        size = int(declared) if declared.isdecimal() else 0
        if size <= self._max_bytes:
            size = 0  # from here on, count what arrives

        async def receive_with_limit() -> Message:
            nonlocal size
            if size <= self._max_bytes:
                message = await receive()
                size += len(message.get("body", b""))
            if size > self._max_bytes:
                raise HTTPException(HTTPStatus.REQUEST_ENTITY_TOO_LARGE)
            return message

        await self.app(scope, receive_with_limit, send)


class DeadlineMiddleware(_HttpMiddleware):
    """Give every request one overall deadline."""

    def __init__(self, app: ASGIApp, seconds: float) -> None:
        super().__init__(app)
        self._seconds = seconds

    async def handle(self, scope: Scope, receive: Receive, send: Send) -> None:
        """Cancel late work and answer 504."""
        try:
            async with asyncio.timeout(self._seconds) as deadline:
                await self.app(scope, receive, send)
        except TimeoutError:
            if not deadline.expired():
                raise
            await problem_response(DEADLINE_EXCEEDED)(scope, receive, send)


class AuthenticationMiddleware(_HttpMiddleware):
    """Require a principal on every path except the probes."""

    def __init__(self, app: ASGIApp, authenticator: Authenticator, audit: AuditSink) -> None:
        super().__init__(app)
        self._authenticator = authenticator
        self._audit = audit

    async def handle(self, scope: Scope, receive: Receive, send: Send) -> None:
        """Check the token before the framework reads the body."""
        if scope["path"] in PUBLIC_PATHS:
            await self.app(scope, receive, send)
            return
        try:
            principal = await self._authenticator.authenticate(_bearer_token(scope))
        except InvalidTokenError:
            self._audit.record(AuditEvent("authenticate", "access-token", AuditResult.FAILURE))
            await problem_response(UNAUTHENTICATED)(scope, receive, send)
        except DependencyUnavailableError:
            await problem_response(DEPENDENCY_UNAVAILABLE)(scope, receive, send)
        else:
            scope.setdefault("state", {})["principal"] = principal
            await self.app(scope, receive, send)


def _bearer_token(scope: Scope) -> str | None:
    scheme, _, token = Headers(scope=scope).get("authorization", "").partition(" ")
    return token.strip() or None if scheme.lower() == "bearer" else None
