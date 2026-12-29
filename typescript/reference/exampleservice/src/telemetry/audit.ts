import type { DestinationStream, Logger } from "pino";
import { createLogger, type LogIdentity } from "./logger.js";

export type AuditEvent = Readonly<{
  /** The client address. */
  source: string;
  actor: string;
  tenant: string;
  action:
    | "authenticate"
    | "authorize"
    | "widget.create"
    | "widget.update"
    | "widget.delete";
  resource: string;
  /** `unknown` is a write whose connection broke before the result. */
  result: "success" | "failure" | "denied" | "unknown";
  requestId: string;
}>;

export interface AuditSink {
  emit(event: AuditEvent): void;
}

export class LogAuditSink implements AuditSink {
  readonly #logger: Logger;

  // The level is fixed. LOG_LEVEL must not silence the audit trail.
  constructor(identity: LogIdentity, destination?: DestinationStream) {
    this.#logger = createLogger(identity, "info", destination).child({
      stream: "audit",
    });
  }

  emit({ requestId, ...event }: AuditEvent): void {
    this.#logger.info({ ...event, request_id: requestId }, "audit event");
  }
}
