import { hasZodFastifySchemaValidationErrors } from "fastify-type-provider-zod";
import { AppError, type ErrorCode } from "../core/errors.js";
import { toFieldErrors } from "./field-errors.js";
import type { Problem } from "./schemas.js";

type ProblemCode =
  | ErrorCode
  | "malformed_request"
  | "validation_failed"
  | "payload_too_large"
  | "unsupported_media_type"
  | "internal_error";

type Definition = Readonly<{ status: number; title: string }>;

const definitions = {
  malformed_request: { status: 400, title: "Malformed request" },
  validation_failed: { status: 400, title: "Validation failed" },
  invalid_cursor: { status: 400, title: "Invalid cursor" },
  idempotency_key_invalid: { status: 400, title: "Invalid idempotency key" },
  unauthenticated: { status: 401, title: "Authentication required" },
  forbidden: { status: 403, title: "Forbidden" },
  not_found: { status: 404, title: "Not found" },
  method_not_allowed: { status: 405, title: "Method not allowed" },
  widget_name_taken: { status: 409, title: "Widget name taken" },
  version_conflict: { status: 409, title: "Version conflict" },
  idempotency_in_progress: { status: 409, title: "Request in progress" },
  payload_too_large: { status: 413, title: "Payload too large" },
  unsupported_media_type: { status: 415, title: "Unsupported media type" },
  idempotency_key_reused: { status: 422, title: "Idempotency key reused" },
  rate_limited: { status: 429, title: "Too many requests" },
  internal_error: { status: 500, title: "Internal error" },
  dependency_unavailable: { status: 503, title: "Dependency unavailable" },
  overloaded: { status: 503, title: "Service overloaded" },
  shutting_down: { status: 503, title: "Service stopping" },
  deadline_exceeded: { status: 504, title: "Deadline exceeded" },
} as const satisfies Readonly<Record<ProblemCode, Definition>>;

const frameworkCodes: Readonly<Record<string, ProblemCode>> = {
  FST_ERR_CTP_BODY_TOO_LARGE: "payload_too_large",
  FST_ERR_CTP_INVALID_MEDIA_TYPE: "unsupported_media_type",
};

const frameworkDetails: Partial<Readonly<Record<ProblemCode, string>>> = {
  malformed_request: "The request could not be read.",
  payload_too_large: "The request body is over the limit.",
  unsupported_media_type: "Send the body as application/json.",
  idempotency_key_invalid: "Send an Idempotency-Key of 1 to 128 characters.",
};

const INTERNAL_DETAIL = "An unexpected error occurred.";

export function toProblem(error: unknown, requestId: string): Problem {
  if (error instanceof AppError) {
    return problem(error.code, error.message, requestId);
  }
  if (hasZodFastifySchemaValidationErrors(error)) {
    // Idempotency-Key is the only header with a schema.
    if (error.validationContext === "headers") {
      return frameworkProblem("idempotency_key_invalid", requestId);
    }
    return {
      ...problem(
        "validation_failed",
        "One or more fields are invalid.",
        requestId,
      ),
      errors: [...toFieldErrors(error.validation)],
    };
  }
  return frameworkProblem(frameworkCode(error), requestId);
}

function problem(
  code: ProblemCode,
  detail: string,
  requestId: string,
): Problem {
  const type = `/problems/${code.replaceAll("_", "-")}`;
  return { type, ...definitions[code], detail, code, requestId };
}

function frameworkProblem(code: ProblemCode, requestId: string): Problem {
  return problem(code, frameworkDetails[code] ?? INTERNAL_DETAIL, requestId);
}

function frameworkCode(error: unknown): ProblemCode {
  if (!(error instanceof Error)) return "internal_error";
  const { code, statusCode } = error as Error & {
    code?: unknown;
    statusCode?: unknown;
  };
  const known = typeof code === "string" ? frameworkCodes[code] : undefined;
  if (known !== undefined) return known;
  // Fastify marks a request that it cannot read with a 4xx status.
  const clientFault =
    typeof statusCode === "number" && statusCode >= 400 && statusCode < 500;
  return clientFault ? "malformed_request" : "internal_error";
}
