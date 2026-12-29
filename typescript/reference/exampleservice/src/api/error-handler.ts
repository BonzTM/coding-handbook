import type { FastifyReply, FastifyRequest } from "fastify";
import { AppError } from "../core/errors.js";
import type { AuditSink } from "../telemetry/audit.js";
import { errorFields } from "../telemetry/logger.js";
import { toProblem } from "./problems.js";

const RETRY_AFTER_SECONDS = "1";
const RETRY_SOON: ReadonlySet<string> = new Set([
  "idempotency_in_progress",
  "overloaded",
]);

export function createErrorHandler(audit: AuditSink) {
  return async (
    error: unknown,
    request: FastifyRequest,
    reply: FastifyReply,
  ): Promise<void> => {
    const body = toProblem(error, request.id);
    auditDenial(error, request, audit);
    // The access record shows a refusal. An error record for each one would
    // flood the log during an overload.
    const expected =
      body.code === "overloaded" || isClientDisconnect(error, reply);
    if (body.status >= 500 && !expected) {
      request.log.error(errorFields(error), "request failed");
    }
    if (RETRY_SOON.has(body.code)) {
      void reply.header("retry-after", RETRY_AFTER_SECONDS);
    }
    await reply.code(body.status).type("application/problem+json").send(body);
  };
}

/** Nobody reads this response, and the service did not fail. */
function isClientDisconnect(error: unknown, reply: FastifyReply): boolean {
  return reply.raw.destroyed && !(error instanceof AppError);
}

function auditDenial(
  error: unknown,
  request: FastifyRequest,
  audit: AuditSink,
): void {
  if (!(error instanceof AppError)) return;
  const resource = request.routeOptions.url ?? "unmatched";
  const actor = request.principal?.subject ?? "anonymous";
  const tenant = request.principal?.tenantId ?? "unknown";
  const common = {
    source: request.ip,
    actor,
    tenant,
    resource,
    requestId: request.id,
  };
  if (error.code === "unauthenticated") {
    audit.emit({ ...common, action: "authenticate", result: "failure" });
  } else if (error.code === "forbidden") {
    audit.emit({ ...common, action: "authorize", result: "denied" });
  }
}
