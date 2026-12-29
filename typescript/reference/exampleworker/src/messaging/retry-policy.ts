export const MAX_ATTEMPTS = 5;
export const ATTEMPT_TIMEOUT_MS = 10_000;

/** The longest wait after each failed attempt. The fifth failure is final. */
const WAIT_CEILINGS_MS = [1_000, 4_000, 16_000, 60_000] as const;

/** Full jitter. Returns undefined when no attempt is left. */
export function retryDelayMs(
  attempt: number,
  random: () => number,
): number | undefined {
  if (attempt >= MAX_ATTEMPTS) return undefined;
  const ceiling = WAIT_CEILINGS_MS[attempt - 1];
  if (ceiling === undefined) throw new RangeError("attempts start at 1");
  return Math.floor(random() * ceiling);
}
