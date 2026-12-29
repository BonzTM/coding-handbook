import { metrics } from "@opentelemetry/api";
import { AppError } from "../core/errors.js";

type WriteOutcome = "new" | "replayed" | "in_progress" | "key_reused";

const REFUSALS: Readonly<Partial<Record<string, WriteOutcome>>> = {
  idempotency_in_progress: "in_progress",
  idempotency_key_reused: "key_reused",
};

export class Instruments {
  readonly #writes = metrics
    .getMeter("widgets")
    .createCounter("widgets.idempotency.outcomes", {
      unit: "{request}",
      description: "Idempotent writes by outcome.",
    });

  /**
   * Counts the outcome of a write with an idempotency key. A replay has the
   * status of the first response, so the HTTP metric cannot show it.
   */
  async idempotentWrite<T extends Readonly<{ created: unknown }>>(
    write: () => Promise<T>,
  ): Promise<T> {
    try {
      const result = await write();
      const outcome = result.created === undefined ? "replayed" : "new";
      this.#writes.add(1, { outcome });
      return result;
    } catch (error: unknown) {
      const outcome =
        error instanceof AppError ? REFUSALS[error.code] : undefined;
      if (outcome !== undefined) this.#writes.add(1, { outcome });
      throw error;
    }
  }
}
