import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FakeClock } from "../../testutil/fake-clock.js";
import { HttpStatusError } from "./fetch-json.js";
import { retry } from "./retry.js";

const START = new Date("2026-08-08T12:00:00Z");

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

function setUp(...failures: readonly unknown[]) {
  const call = vi.fn(() => Promise.resolve("answer"));
  for (const failure of failures) call.mockRejectedValueOnce(failure);
  const stop = new AbortController();
  const result = retry(call, {
    deadline: new Date(START.getTime() + 10_000),
    signal: stop.signal,
    clock: new FakeClock(START),
    random: () => 0.5,
  });
  // The assertion of a test can come later than the rejection.
  result.catch(() => undefined);
  return { call, result, stop };
}

const busy = (retryAfter?: string) =>
  new HttpStatusError("identity returned 503", 503, retryAfter);

describe("retry", () => {
  it.each([
    ["seconds", "9"],
    ["a date", "Sat, 08 Aug 2026 12:00:09 GMT"],
  ])("waits for Retry-After in %s when it fits", async (_form, value) => {
    const { call, result } = setUp(busy(value));
    await vi.advanceTimersByTimeAsync(8_999);
    expect(call).toHaveBeenCalledTimes(1);
    await vi.advanceTimersByTimeAsync(1);

    expect(await result).toBe("answer");
  });

  it.each(["10", "3600", "Sat, 08 Aug 2026 13:00:00 GMT"])(
    "fails at once when Retry-After %s does not fit the deadline",
    async (value) => {
      const { call, result } = setUp(busy(value));

      await expect(result).rejects.toMatchObject({ status: 503 });
      expect(call).toHaveBeenCalledTimes(1);
      expect(vi.getTimerCount()).toBe(0);
    },
  );

  it("backs off without the header and stops after three attempts", async () => {
    const reset = new TypeError("fetch failed", { cause: new Error("reset") });
    const { call, result } = setUp(reset, busy(), busy(), busy());
    await vi.advanceTimersByTimeAsync(100);
    expect(call).toHaveBeenCalledTimes(2);
    await vi.advanceTimersByTimeAsync(400);

    await expect(result).rejects.toMatchObject({ status: 503 });
    expect(call).toHaveBeenCalledTimes(3);
  });

  it.each([
    ["a client error", new HttpStatusError("returned 404", 404)],
    ["a defect", new TypeError("x is not a function")],
  ])("does not repeat after %s", async (_name, failure) => {
    const { call, result } = setUp(failure);

    await expect(result).rejects.toBe(failure);
    expect(call).toHaveBeenCalledTimes(1);
  });

  it("stops waiting when the caller leaves", async () => {
    const { call, result, stop } = setUp(busy("5"));
    await vi.advanceTimersByTimeAsync(1_000);
    stop.abort(new Error("caller stopped"));

    await expect(result).rejects.toThrow("caller stopped");
    expect(call).toHaveBeenCalledTimes(1);
  });
});
