import type { WidgetProjection } from "../core/widget-projection.js";
import { MemoryProjection } from "./memory-projection.js";

/**
 * The identity of an event across deliveries, for one consumer. Without the
 * consumer, a second consumer in the same database would lose the event.
 */
export type EventKey = Readonly<{
  consumer: string;
  source: string;
  id: string;
}>;

/** The number of attempts, starting at 1, or proof of an earlier success. */
export type Attempt = number | "applied";

export type InboxOutcome = "applied" | "duplicate";

/** The state that the consumer keeps in its own database. */
export interface Inbox {
  /**
   * Counts an attempt, and commits before the work, so that a crash also
   * counts. An event that was applied is not counted: when its
   * acknowledgement fails again and again, it must not become a dead letter.
   */
  beginAttempt(event: EventKey): Promise<Attempt>;
  /** Takes one attempt back, because an outage or a shutdown ended it. */
  takeBackAttempt(event: EventKey): Promise<void>;
  /**
   * Runs the effect in the transaction that marks the event as applied. The
   * effect writes through the projection that it gets. Another connection would
   * commit apart from the mark.
   */
  applyOnce(
    event: EventKey,
    effect: (projection: WidgetProjection) => Promise<void>,
    signal: AbortSignal,
  ): Promise<InboxOutcome>;
  /** Rejects while the database is unavailable. */
  check(): Promise<void>;
}

export class MemoryInbox implements Inbox {
  readonly projection = new MemoryProjection();
  readonly #attempts = new Map<string, number>();
  readonly #applied = new Set<string>();
  readonly #running = new Map<string, Promise<void>>();

  beginAttempt(event: EventKey): Promise<Attempt> {
    if (this.#applied.has(keyOf(event))) return Promise.resolve("applied");
    const count = (this.#attempts.get(keyOf(event)) ?? 0) + 1;
    this.#attempts.set(keyOf(event), count);
    return Promise.resolve(count);
  }

  takeBackAttempt(event: EventKey): Promise<void> {
    const count = this.#attempts.get(keyOf(event)) ?? 0;
    this.#attempts.set(keyOf(event), Math.max(0, count - 1));
    return Promise.resolve();
  }

  async applyOnce(
    event: EventKey,
    effect: (projection: WidgetProjection) => Promise<void>,
    signal: AbortSignal,
  ): Promise<InboxOutcome> {
    const key = keyOf(event);
    const earlier = this.#running.get(key);
    if (earlier !== undefined) await earlier;
    if (this.#applied.has(key)) return "duplicate";
    const transaction = new MemoryProjection(this.projection);
    const work = effect(transaction);
    this.#running.set(key, work);
    try {
      await work;
      signal.throwIfAborted();
      transaction.commit();
      this.#applied.add(key);
      return "applied";
    } finally {
      this.#running.delete(key);
    }
  }

  check(): Promise<void> {
    return Promise.resolve();
  }
}

function keyOf({ consumer, source, id }: EventKey): string {
  return JSON.stringify([consumer, source, id]);
}
