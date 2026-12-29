"""Audit records. Fields: platform/security.md, "Audit"."""

import logging

from exampleservice.context import source
from exampleservice.core.audit import AuditEvent
from exampleservice.telemetry.logging import AUDIT_LOGGER


class LogAuditSink:
    """Write audit events to the logger that ignores LOG_LEVEL."""

    def __init__(self) -> None:
        self._logger = logging.getLogger(AUDIT_LOGGER)

    def record(self, event: AuditEvent) -> None:
        """Write one event. The formatter adds the time and the request."""
        self._logger.info(
            "audit event",
            extra={
                "stream": "audit",
                "source": source.get(),
                "actor": event.principal.subject if event.principal else None,
                "tenant": event.principal.tenant_id if event.principal else None,
                "action": event.action,
                "resource": event.resource,
                "result": event.result.value,
            },
        )
