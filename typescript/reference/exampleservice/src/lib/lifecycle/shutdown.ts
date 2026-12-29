import type { ShutdownBudgets } from "../../config/index.js";
import { settlesWithin, delay } from "./timing.js";
import { ServiceError } from "../../core/service-error.js";

export type ShutdownSteps = Readonly<{
  /** Readiness turns false. The listener still accepts requests. */
  beginDrain: () => void;
  /** Stops the listener. Resolves when accepted requests have finished. */
  closeListener: () => Promise<void>;
  /** Cancels the requests that are still running. */
  cancelInFlight: () => void;
  /** Closes pools and clients, then flushes telemetry. */
  closeResources: () => Promise<void>;
}>;

export async function shutDown(
  steps: ShutdownSteps,
  budgets: ShutdownBudgets,
): Promise<void> {
  steps.beginDrain();
  await delay(budgets.drainDelayMs);
  const listenerClosed = steps.closeListener();
  if (!(await settlesWithin(listenerClosed, budgets.inFlightMs))) {
    steps.cancelInFlight();
  }
  const closed = listenerClosed.then(steps.closeResources);
  if (!(await settlesWithin(closed, budgets.closeMs))) {
    throw new ServiceError(
      "resources did not close within the shutdown budget",
    );
  }
}
