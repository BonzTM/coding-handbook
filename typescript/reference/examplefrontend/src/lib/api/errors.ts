import { z } from "zod";

const problemSchema = z.object({
  title: z.string(),
  detail: z.string().optional(),
  code: z.string(),
  requestId: z.string(),
});

export type ApiErrorKind = "aborted" | "http" | "invalid-response" | "network";

type ApiErrorOptions = Readonly<{
  cause?: unknown;
  status?: number;
  code?: string;
  requestId?: string;
}>;

export class ApiError extends Error {
  override readonly name = "ApiError";
  readonly kind: ApiErrorKind;
  readonly status: number | undefined;
  /** The stable problem code. Branch on this, not on the message. */
  readonly code: string | undefined;
  /** Shown to the user, so that support can find the request. */
  readonly requestId: string | undefined;

  constructor(
    kind: ApiErrorKind,
    message: string,
    options: ApiErrorOptions = {},
  ) {
    super(message, { cause: options.cause });
    this.kind = kind;
    this.status = options.status;
    this.code = options.code;
    this.requestId = options.requestId;
  }
}

export function mapHttpError(status: number, body: unknown): ApiError {
  const problem = problemSchema.safeParse(body);
  if (!problem.success) {
    return new ApiError(
      "http",
      `Request failed with status ${String(status)}`,
      {
        status,
      },
    );
  }
  const { title, detail, code, requestId } = problem.data;
  return new ApiError("http", detail ?? title, { status, code, requestId });
}
