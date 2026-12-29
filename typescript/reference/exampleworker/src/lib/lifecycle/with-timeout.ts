import { ServiceError } from "../../core/service-error.js";

/** Ends at the time limit, even when the work ignores its signal. */
export async function withTimeout<T>(
  ms: number,
  stop: AbortSignal,
  work: (signal: AbortSignal) => Promise<T>,
): Promise<T> {
  stop.throwIfAborted();
  const timeout = new AbortController();
  const timer = setTimeout(() => {
    timeout.abort(new ServiceError("the attempt timed out"));
  }, ms);
  const signal = AbortSignal.any([stop, timeout.signal]);
  const aborted = new Promise<never>((_resolve, reject) => {
    signal.addEventListener(
      "abort",
      () => {
        reject(signal.reason as Error);
      },
      { once: true },
    );
  });
  try {
    return await Promise.race([work(signal), aborted]);
  } finally {
    clearTimeout(timer);
  }
}
