import type { Clock } from "../../core/clock.js";
import { delay } from "../lifecycle/timing.js";
import { HttpStatusError } from "./fetch-json.js";

const MAX_ATTEMPTS = 3;
const FIRST_WAIT_MS = 200;
const TRANSIENT_STATUS: ReadonlySet<number> = new Set([429, 502, 503, 504]);

export type RetryOptions = Readonly<{
  /** The time at which the caller stops waiting. */
  deadline: Date;
  signal: AbortSignal;
  clock: Clock;
  random: () => number;
}>;

/**
 * Repeats a call that is safe to repeat. A wait that does not fit the deadline
 * ends the call at once, because its answer would come too late.
 */
export async function retry<T>(
  call: () => Promise<T>,
  options: RetryOptions,
): Promise<T> {
  const { clock, deadline, random, signal } = options;
  for (let attempt = 1; ; attempt += 1) {
    try {
      return await call();
    } catch (error: unknown) {
      if (attempt === MAX_ATTEMPTS || !isTransient(error, signal)) throw error;
      const now = clock.now();
      const ceiling = FIRST_WAIT_MS * 4 ** (attempt - 1);
      const waitMs = retryAfterMs(error, now) ?? random() * ceiling;
      if (now.getTime() + waitMs >= deadline.getTime()) throw error;
      await delay(waitMs, signal);
      signal.throwIfAborted();
    }
  }
}

function isTransient(error: unknown, signal: AbortSignal): boolean {
  if (signal.aborted) return false;
  if (error instanceof HttpStatusError) {
    return TRANSIENT_STATUS.has(error.status);
  }
  // `fetch` reports a broken connection as a TypeError with a cause.
  const networkFailure =
    error instanceof TypeError && error.cause !== undefined;
  const timeout =
    error instanceof DOMException && error.name === "TimeoutError";
  return networkFailure || timeout;
}

/** Reads seconds or an HTTP date. */
function retryAfterMs(error: unknown, now: Date): number | undefined {
  const value = error instanceof HttpStatusError ? error.retryAfter : undefined;
  if (value === undefined) return undefined;
  if (/^\d{1,9}$/.test(value)) return Number(value) * 1_000;
  const date = Date.parse(value);
  return Number.isNaN(date) ? undefined : Math.max(0, date - now.getTime());
}
