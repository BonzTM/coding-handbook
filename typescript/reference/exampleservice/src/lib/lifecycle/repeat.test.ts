import { expect, it, vi } from "vitest";
import { repeat } from "./repeat.js";

it("tells a running job to stop, and starts no other run", async () => {
  const stop = new AbortController();
  const batches = vi.fn();
  const job = vi.fn(async (signal: AbortSignal) => {
    // A job with a thousand batches. It checks the signal between them.
    for (let batch = 0; batch < 1_000 && !signal.aborted; batch += 1) {
      batches();
      await Promise.resolve();
    }
  });
  const running = repeat(job, {
    intervalMs: 1,
    retryMs: 1,
    signal: stop.signal,
    onError: () => undefined,
  });
  await Promise.resolve();
  stop.abort();
  await running;

  expect(job).toHaveBeenCalledTimes(1);
  expect(batches.mock.calls.length).toBeLessThan(10);
});
