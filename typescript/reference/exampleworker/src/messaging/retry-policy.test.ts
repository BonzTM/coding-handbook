import { expect, it } from "vitest";
import { retryDelayMs } from "./retry-policy.js";

it("grows the wait to the shared ceilings and stops after five attempts", () => {
  const longest = [1, 2, 3, 4, 5].map((n) => retryDelayMs(n, () => 0.9999));

  expect(longest).toEqual([999, 3_999, 15_998, 59_994, undefined]);
  expect(retryDelayMs(3, () => 0)).toBe(0);
});
