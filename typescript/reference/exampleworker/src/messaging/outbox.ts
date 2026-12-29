import type { Logger } from "pino";
import type { Clock } from "../core/clock.js";
import { delay } from "../lib/lifecycle/timing.js";
import type { Instruments } from "../telemetry/instruments.js";
import { errorFields } from "../telemetry/logger.js";
import type { Broker, OutgoingMessage } from "./broker.js";

const CLAIM_LEASE_MS = 30_000;

export interface OutboxStore {
  /**
   * Claims unsent messages until the lease ends. Two relays never hold the same
   * claim. In PostgreSQL, use `FOR UPDATE SKIP LOCKED`.
   */
  claim(
    limit: number,
    now: Date,
    leaseUntil: Date,
  ): Promise<readonly OutgoingMessage[]>;
  markSent(id: string): Promise<void>;
}

type Entry = Readonly<{ message: OutgoingMessage; claimedUntil: Date }>;

export class MemoryOutbox implements OutboxStore {
  readonly #entries = new Map<string, Entry>();

  get size(): number {
    return this.#entries.size;
  }

  /** A durable store writes this row in the transaction of the state change. */
  add(message: OutgoingMessage): void {
    this.#entries.set(message.id, { message, claimedUntil: new Date(0) });
  }

  claim(
    limit: number,
    now: Date,
    leaseUntil: Date,
  ): Promise<readonly OutgoingMessage[]> {
    const free = [...this.#entries.values()]
      .filter(({ claimedUntil }) => claimedUntil <= now)
      .slice(0, limit)
      .map(({ message }) => message);
    for (const message of free) {
      this.#entries.set(message.id, { message, claimedUntil: leaseUntil });
    }
    return Promise.resolve(free);
  }

  markSent(id: string): Promise<void> {
    this.#entries.delete(id);
    return Promise.resolve();
  }
}

export type OutboxRelayOptions = Readonly<{
  pollIntervalMs: number;
  batchSize: number;
  store: OutboxStore;
  broker: Broker;
  clock: Clock;
  instruments: Instruments;
  logger: Logger;
}>;

export class OutboxRelay {
  readonly #options: OutboxRelayOptions;

  constructor(options: OutboxRelayOptions) {
    this.#options = options;
  }

  /** Publishes until the signal aborts. A failed batch is tried again. */
  async run(signal: AbortSignal): Promise<void> {
    const isActive = (): boolean => !signal.aborted;
    while (isActive()) {
      try {
        const published = await this.publishBatch(signal);
        if (published === this.#options.batchSize) continue;
      } catch (error: unknown) {
        if (isActive()) {
          this.#options.logger.warn(errorFields(error), "outbox batch failed");
        }
      }
      await delay(this.#options.pollIntervalMs, signal);
    }
  }

  async publishBatch(signal: AbortSignal): Promise<number> {
    const { store, broker, clock, batchSize, instruments } = this.#options;
    const now = clock.now();
    const leaseUntil = new Date(now.getTime() + CLAIM_LEASE_MS);
    const messages = await store.claim(batchSize, now, leaseUntil);
    let published = 0;
    try {
      for (const message of messages) {
        await broker.publish(message, signal);
        // A crash here publishes the message again. The inbox removes it.
        await store.markSent(message.id);
        published += 1;
      }
    } finally {
      instruments.published(published);
    }
    return published;
  }
}
