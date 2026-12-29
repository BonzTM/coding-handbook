"""Evidence of security-relevant actions."""

from dataclasses import dataclass
from enum import StrEnum
from typing import Protocol

from exampleservice.core.identity import Principal


class AuditResult(StrEnum):
    """Outcome of an audited action."""

    SUCCESS = "success"
    FAILURE = "failure"
    DENIED = "denied"
    UNKNOWN = "unknown"  # the write was cut off, so it may have happened


@dataclass(frozen=True, slots=True)
class AuditEvent:
    """Identifiers only. Never put a payload, token or personal data here."""

    action: str
    resource: str
    result: AuditResult
    principal: Principal | None = None


class AuditSink(Protocol):
    """Destination that the application log level cannot silence."""

    def record(self, event: AuditEvent) -> None:
        """Write one event."""
        ...
