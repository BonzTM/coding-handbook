import { delay } from "./timing.js";

export type RepeatOptions = Readonly<{
  /** Time until the next run after a success. */
  intervalMs: number;
  /** Time until the next run after a failure. */
  retryMs: number;
  signal: AbortSignal;
  onError: (error: unknown) => void;
}>;

/** Runs the work now and then again until the signal aborts. Runs never overlap. */
export async function repeat(
  work: () => Promise<void>,
  options: RepeatOptions,
): Promise<void> {
  const isActive = (): boolean => !options.signal.aborted;
  while (isActive()) {
    let waitMs = options.intervalMs;
    try {
      await work();
    } catch (error: unknown) {
      waitMs = options.retryMs;
      if (isActive()) options.onError(error);
    }
    await delay(waitMs, options.signal);
  }
}
