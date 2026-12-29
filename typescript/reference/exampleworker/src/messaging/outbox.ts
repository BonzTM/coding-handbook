import type { Logger } from "pino";
import type { Clock } from "../core/clock.js";
import { delay } from "../lib/lifecycle/timing.js";
import { withTimeout } from "../lib/lifecycle/with-timeout.js";
import type { Instruments } from "../telemetry/instruments.js";
import { errorFields } from "../telemetry/logger.js";
import type { Broker, OutgoingMessage } from "./broker.js";
import type { DeadLetterStore } from "./dead-letters.js";
import { MAX_ATTEMPTS, retryDelayMs } from "./retry-policy.js";

const PUBLISH_TIMEOUT_MS = 3_000;
/** No new publish starts after this time, so the lock is never held for long. */
const BATCH_BUDGET_MS = 10_000;

export interface OutboxBatch {
  /** The oldest unsent messages, in the order of their inserts. */
  readonly messages: readonly OutgoingMessage[];
  markSent(message: OutgoingMessage): Promise<void>;
  /** Counts a refusal by the broker and returns the total. */
  countRefusal(message: OutgoingMessage): Promise<number>;
  moveToDeadLetters(message: OutgoingMessage, reason: string): Promise<void>;
}

export interface OutboxStore {
  /**
   * Runs the work in one transaction, and only while no other relay works.
   * Returns undefined when another relay holds the lock.
   *
   * In PostgreSQL, take `pg_try_advisory_xact_lock` and sort by a sequence. Do
   * not use `SKIP LOCKED`: a second relay could publish a later event of the
   * same subject first.
   */
  withBatch<T>(
    limit: number,
    work: (batch: OutboxBatch) => Promise<T>,
  ): Promise<T | undefined>;
}

interface Entry {
  readonly message: OutgoingMessage;
  refusals: number;
}

export class MemoryOutbox implements OutboxStore {
  readonly #entries = new Map<string, Entry>();
  readonly #deadLetters: DeadLetterStore;
  readonly #clock: Clock;
  #locked = false;

  constructor(deadLetters: DeadLetterStore, clock: Clock) {
    this.#deadLetters = deadLetters;
    this.#clock = clock;
  }

  get size(): number {
    return this.#entries.size;
  }

  /**
   * A durable store writes this row in the transaction of the state change,
   * after it locked the row of the entity. The order then matches the changes.
   */
  add(message: OutgoingMessage): void {
    this.#entries.set(message.id, { message, refusals: 0 });
  }

  async withBatch<T>(
    limit: number,
    work: (batch: OutboxBatch) => Promise<T>,
  ): Promise<T | undefined> {
    if (this.#locked) return undefined;
    this.#locked = true;
    try {
      return await work(this.#batch(limit));
    } finally {
      this.#locked = false;
    }
  }

  #batch(limit: number): OutboxBatch {
    return {
      messages: [...this.#entries.values()]
        .slice(0, limit)
        .map(({ message }) => message),
      markSent: ({ id }) => {
        this.#entries.delete(id);
        return Promise.resolve();
      },
      countRefusal: ({ id }) => {
        const entry = this.#entries.get(id);
        if (entry === undefined) return Promise.resolve(0);
        entry.refusals += 1;
        return Promise.resolve(entry.refusals);
      },
      moveToDeadLetters: async ({ id, body }, reason) => {
        await this.#deadLetters.add({
          messageId: id,
          body,
          class: "exhausted",
          reason,
          attempts: MAX_ATTEMPTS,
          deadLetteredAt: this.#clock.now(),
        });
        this.#entries.delete(id);
      },
    };
  }
}

export type OutboxRelayOptions = Readonly<{
  pollIntervalMs: number;
  batchSize: number;
  store: OutboxStore;
  broker: Broker;
  clock: Clock;
  random: () => number;
  instruments: Instruments;
  logger: Logger;
}>;

/** The time to wait before the next batch, or undefined to continue. */
type Pause = number | undefined;

export class OutboxRelay {
  readonly #options: OutboxRelayOptions;

  constructor(options: OutboxRelayOptions) {
    this.#options = options;
  }

  /** Publishes until the signal aborts. A failed batch is tried again. */
  async run(signal: AbortSignal): Promise<void> {
    const isActive = (): boolean => !signal.aborted;
    while (isActive()) {
      let waitMs = this.#options.pollIntervalMs;
      try {
        waitMs = await this.publishBatch(signal);
      } catch (error: unknown) {
        this.#options.logger.warn(errorFields(error), "outbox batch failed");
      }
      await delay(waitMs, signal);
    }
  }

  /** Publishes in order and returns the time to wait before the next batch. */
  async publishBatch(signal: AbortSignal): Promise<number> {
    const { store, batchSize, clock, pollIntervalMs } = this.#options;
    const waitMs = await store.withBatch(batchSize, async (batch) => {
      const end = clock.now().getTime() + BATCH_BUDGET_MS;
      for (const message of batch.messages) {
        if (signal.aborted || clock.now().getTime() >= end) return 0;
        const pause = await this.#publish(batch, message, signal);
        // Later messages wait, because they can belong to the same subject.
        if (pause !== undefined) return pause;
      }
      return batch.messages.length === batchSize ? 0 : pollIntervalMs;
    });
    return waitMs ?? pollIntervalMs;
  }

  async #publish(
    batch: OutboxBatch,
    message: OutgoingMessage,
    signal: AbortSignal,
  ): Promise<Pause> {
    const { broker, instruments } = this.#options;
    try {
      await withTimeout(PUBLISH_TIMEOUT_MS, signal, (attempt) =>
        broker.publish(message, attempt),
      );
    } catch (error: unknown) {
      return this.#fail(batch, message, error, signal);
    }
    // A crash here publishes the message again. The inbox removes it.
    await batch.markSent(message);
    instruments.published("published");
    return undefined;
  }

  /** Only a refusal by a broker that answers counts against the message. */
  async #fail(
    batch: OutboxBatch,
    message: OutgoingMessage,
    error: unknown,
    signal: AbortSignal,
  ): Promise<Pause> {
    const { instruments, logger, pollIntervalMs, random } = this.#options;
    const fields = { ...errorFields(error), message_id: message.id };
    if (signal.aborted) return pollIntervalMs;
    if (!(await this.#brokerAccepts())) {
      logger.warn(fields, "broker unavailable");
      return pollIntervalMs;
    }
    const refusals = await batch.countRefusal(message);
    const waitMs = retryDelayMs(refusals, random);
    if (waitMs !== undefined) {
      instruments.published("refused");
      logger.warn({ ...fields, attempt: refusals }, "broker refused an event");
      return waitMs;
    }
    await batch.moveToDeadLetters(message, fields.error_message);
    instruments.published("dead_lettered");
    logger.error(fields, "outbox event dead-lettered");
    return undefined;
  }

  async #brokerAccepts(): Promise<boolean> {
    try {
      await withTimeout(1_000, new AbortController().signal, () =>
        this.#options.broker.check(),
      );
      return true;
    } catch {
      return false;
    }
  }
}
