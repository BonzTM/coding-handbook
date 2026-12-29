import { describe, expect, it, vi } from "vitest";
import { FakeClock } from "../../testutil/fake-clock.js";
import { Readiness } from "./readiness.js";

function setUp(check: () => Promise<boolean>) {
  const clock = new FakeClock(new Date("2026-08-08T12:00:00.000Z"));
  const spy = vi.fn(check);
  return { clock, spy, readiness: new Readiness({ clock, check: spy }) };
}

describe("Readiness", () => {
  it("is false before start and during drain", async () => {
    const { readiness } = setUp(() => Promise.resolve(true));

    expect(await readiness.isReady()).toBe(false);
    readiness.open();
    expect(await readiness.isReady()).toBe(true);
    readiness.drain();
    expect(await readiness.isReady()).toBe(false);
  });

  it("caches a check for one second", async () => {
    const { clock, readiness, spy } = setUp(() => Promise.resolve(true));
    readiness.open();
    await readiness.isReady();
    await readiness.isReady();
    expect(spy).toHaveBeenCalledTimes(1);
    clock.advance(1_000);
    await readiness.isReady();
    expect(spy).toHaveBeenCalledTimes(2);
  });

  it("is false when a dependency fails", async () => {
    const { readiness } = setUp(() => Promise.reject(new Error("down")));
    readiness.open();

    expect(await readiness.isReady()).toBe(false);
  });

  it("is false when a dependency hangs", async () => {
    vi.useFakeTimers();
    try {
      const { readiness } = setUp(() => new Promise(() => undefined));
      readiness.open();
      const ready = readiness.isReady();
      await vi.advanceTimersByTimeAsync(1_000);
      expect(await ready).toBe(false);
    } finally {
      vi.useRealTimers();
    }
  });
});
