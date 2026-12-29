"""Request facts shared by the inbound boundary and the log sinks."""

from contextvars import ContextVar

request_id: ContextVar[str | None] = ContextVar("request_id", default=None)
# Client address of a request, or the service that sent an event.
source: ContextVar[str | None] = ContextVar("source", default=None)
