import type { Clock } from "../core/clock.js";
import type { Broker, Delivery, OutgoingMessage } from "./broker.js";
import { ServiceError } from "../core/service-error.js";

const REMEMBERED_IDS = 10_000;

/** Models at-least-once delivery with delayed redelivery. Not durable. */
export class MemoryBroker implements Broker {
  readonly #clock: Clock;
  readonly #capacity: number;
  readonly #ready: OutgoingMessage[] = [];
  readonly #seen = new Set<string>();
  readonly #timers = new Set<NodeJS.Timeout>();
  /** Publication time of each message that nobody acknowledged. */
  readonly #pending = new Map<OutgoingMessage, number>();
  #wake = Promise.withResolvers<undefined>();
  #closed = false;

  constructor(clock: Clock, capacity = 1_000) {
    this.#clock = clock;
    this.#capacity = capacity;
  }

  get depth(): number {
    return this.#pending.size;
  }

  oldestMessageAgeMs(): number {
    if (this.#pending.size === 0) return 0;
    const oldest = Math.min(...this.#pending.values());
    return this.#clock.now().getTime() - oldest;
  }

  publish(message: OutgoingMessage, signal: AbortSignal): Promise<void> {
    return Promise.try(() => {
      signal.throwIfAborted();
      this.#requireSpace();
      if (this.#seen.has(message.messageId)) return;
      this.#remember(message.messageId);
      const queued = { ...message };
      this.#pending.set(queued, this.#clock.now().getTime());
      this.#enqueue(queued);
    });
  }

  async *subscribe(signal: AbortSignal): AsyncIterable<Delivery> {
    const wake = (): void => {
      this.#wake.resolve(undefined);
    };
    const isActive = (): boolean => !signal.aborted && !this.#closed;
    signal.addEventListener("abort", wake, { once: true });
    try {
      while (isActive()) {
        const next = this.#ready.shift();
        if (next !== undefined) yield this.#deliver(next);
        else await this.#nextWake();
      }
    } finally {
      signal.removeEventListener("abort", wake);
    }
  }

  isHealthy(): boolean {
    return !this.#closed;
  }

  check(): Promise<void> {
    return Promise.try(() => {
      this.#requireSpace();
    });
  }

  /** Real brokers forget an ID after some time. This one keeps the newest. */
  #remember(messageId: string): void {
    this.#seen.add(messageId);
    const [oldest] = this.#seen;
    if (this.#seen.size > REMEMBERED_IDS && oldest !== undefined) {
      this.#seen.delete(oldest);
    }
  }

  #requireSpace(): void {
    if (this.#closed) throw new ServiceError("the broker is closed");
    if (this.depth >= this.#capacity)
      throw new ServiceError("the queue is full");
  }

  close(): Promise<void> {
    this.#closed = true;
    for (const timer of this.#timers) clearTimeout(timer);
    this.#timers.clear();
    this.#wake.resolve(undefined);
    return Promise.resolve();
  }

  async #nextWake(): Promise<void> {
    await this.#wake.promise;
    this.#wake = Promise.withResolvers();
  }

  #enqueue(message: OutgoingMessage): void {
    this.#ready.push(message);
    this.#wake.resolve(undefined);
  }

  #deliver(message: OutgoingMessage): Delivery {
    return {
      messageId: message.messageId,
      body: message.body,
      ack: () => {
        this.#pending.delete(message);
        return Promise.resolve();
      },
      release: () => {
        this.#enqueue(message);
        return Promise.resolve();
      },
      retryAfter: (delayMs) => {
        const timer = setTimeout(() => {
          this.#timers.delete(timer);
          this.#enqueue(message);
        }, delayMs);
        this.#timers.add(timer);
        return Promise.resolve();
      },
    };
  }
}
