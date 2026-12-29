import { describe, expect, it } from "vitest";
import { loadConfig } from "./index.js";

describe("loadConfig", () => {
  it("applies the platform defaults", () => {
    expect(loadConfig({})).toMatchObject({
      environment: "production",
      http: { port: 8080 },
      shutdown: { drainDelayMs: 5_000, inFlightMs: 15_000, closeMs: 5_000 },
    });
  });

  it.each([
    [{ CONSUMER_CONCURRENCY: "0" }],
    [{ HTTP_PORT: "12x" }],
    [{ APP_ENV: "Production" }],
    [{ DRAIN_DELAY_MS: "10000", IN_FLIGHT_TIMEOUT_MS: "20000" }],
  ])("rejects %j", (env) => {
    expect(() => loadConfig(env)).toThrow("invalid configuration");
  });
});
