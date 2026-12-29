import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { shutDown, type ShutdownSteps } from "./shutdown.js";

const budgets = { drainDelayMs: 5_000, inFlightMs: 15_000, closeMs: 5_000 };

beforeEach(() => {
  vi.useFakeTimers();
});

afterEach(() => {
  vi.useRealTimers();
});

function setUp(overrides: Partial<ShutdownSteps> = {}) {
  const events: string[] = [];
  const requests = Promise.withResolvers<undefined>();
  const steps: ShutdownSteps = {
    beginDrain: () => events.push("drain"),
    closeListener: async () => {
      events.push("close listener");
      await requests.promise;
    },
    cancelInFlight: () => {
      events.push("cancel");
      requests.resolve(undefined);
    },
    closeResources: () => {
      events.push("close resources");
      return Promise.resolve();
    },
    ...overrides,
  };
  return { events, requests, steps };
}

describe("shutDown", () => {
  it("keeps the listener open for the drain delay", async () => {
    const { events, requests, steps } = setUp();
    const stopped = shutDown(steps, budgets);

    await vi.advanceTimersByTimeAsync(4_999);
    expect(events).toEqual(["drain"]);
    await vi.advanceTimersByTimeAsync(1);
    expect(events).toEqual(["drain", "close listener"]);
    requests.resolve(undefined);
    await stopped;
  });

  it("lets accepted work finish without a cancel", async () => {
    const { events, requests, steps } = setUp();
    const stopped = shutDown(steps, budgets);

    await vi.advanceTimersByTimeAsync(5_000 + 14_999);
    requests.resolve(undefined);
    await stopped;
    expect(events).toEqual(["drain", "close listener", "close resources"]);
  });

  it("cancels work that outlives its budget, then closes", async () => {
    const { events, steps } = setUp();
    const stopped = shutDown(steps, budgets);

    await vi.advanceTimersByTimeAsync(5_000 + 15_000);
    await stopped;
    expect(events.slice(2)).toEqual(["cancel", "close resources"]);
  });

  it("fails when a resource does not close", async () => {
    const { requests, steps } = setUp({
      closeResources: () => new Promise(() => undefined),
    });
    requests.resolve(undefined);
    const stopped = expect(shutDown(steps, budgets)).rejects.toThrow("budget");

    await vi.advanceTimersByTimeAsync(5_000 + 5_000);
    await stopped;
  });
});
