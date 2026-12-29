import { delay } from "./timing.js";

export type RepeatOptions = Readonly<{
  /** Time until the next run after a success. */
  intervalMs: number;
  /** Time until the next run after a failure. */
  retryMs: number;
  signal: AbortSignal;
  onError: (error: unknown) => void;
}>;

/**
 * Runs the work now and then again until the signal aborts. Runs never overlap.
 * The work must check the signal between its batches. A run that ignores it uses
 * up the close budget, and then the pool and telemetry do not close.
 */
export async function repeat(
  work: (signal: AbortSignal) => Promise<void>,
  options: RepeatOptions,
): Promise<void> {
  const isActive = (): boolean => !options.signal.aborted;
  while (isActive()) {
    let waitMs = options.intervalMs;
    try {
      await work(options.signal);
    } catch (error: unknown) {
      waitMs = options.retryMs;
      if (isActive()) options.onError(error);
    }
    await delay(waitMs, options.signal);
  }
}
