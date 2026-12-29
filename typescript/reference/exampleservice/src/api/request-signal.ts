import type { ServerResponse } from "node:http";
import { deadlineExceeded } from "../core/errors.js";

/**
 * Builds the cancellation signal of one request. It aborts when the client
 * leaves before the response is complete, or when the deadline passes.
 *
 * Fastify's `request.signal` and `handlerTimeout` do not work for a request
 * with a body: https://github.com/fastify/fastify/issues/7348. Replace this
 * module when that issue is fixed.
 */
export function createRequestSignal(
  response: ServerResponse,
  timeoutMs: number,
): AbortSignal {
  const controller = new AbortController();
  const timer = setTimeout(() => {
    controller.abort(deadlineExceeded());
  }, timeoutMs);
  response.once("close", () => {
    clearTimeout(timer);
    if (!response.writableFinished) {
      controller.abort(new Error("client disconnected"));
    }
  });
  return controller.signal;
}
