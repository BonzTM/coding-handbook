/** The identity of an event across deliveries. */
export type EventKey = Readonly<{ source: string; id: string }>;

export type InboxOutcome = "applied" | "duplicate";

/**
 * The state that the consumer keeps in its own database.
 *
 * A durable store must:
 * - write the inbox row and the effect in one transaction;
 * - commit `beginAttempt` before the work, so that a crash also counts.
 */
export interface Inbox {
  /** Counts an attempt and returns the total, starting at 1. */
  beginAttempt(event: EventKey): Promise<number>;
  /** Takes one attempt back, because an outage or a shutdown ended it. */
  takeBackAttempt(event: EventKey): Promise<void>;
  applyOnce(
    event: EventKey,
    effect: () => Promise<void>,
  ): Promise<InboxOutcome>;
  /** Rejects while the database is unavailable. */
  check(): Promise<void>;
}

export class MemoryInbox implements Inbox {
  readonly #attempts = new Map<string, number>();
  readonly #applied = new Map<string, Promise<void>>();

  beginAttempt(event: EventKey): Promise<number> {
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
    effect: () => Promise<void>,
  ): Promise<InboxOutcome> {
    const key = keyOf(event);
    const earlier = this.#applied.get(key);
    if (earlier !== undefined) {
      await earlier;
      return "duplicate";
    }
    const work = effect();
    this.#applied.set(key, work);
    try {
      await work;
      return "applied";
    } catch (error: unknown) {
      this.#applied.delete(key);
      throw error;
    }
  }

  check(): Promise<void> {
    return Promise.resolve();
  }
}

function keyOf({ source, id }: EventKey): string {
  return JSON.stringify([source, id]);
}
