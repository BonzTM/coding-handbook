import type { Logger } from "pino";
import type { Clock } from "../core/clock.js";
import {
  PermanentError,
  type EventProcessor,
  type WidgetEvent,
} from "../core/events.js";
import type { Instruments, ProcessOutcome } from "../telemetry/instruments.js";
import { errorFields } from "../telemetry/logger.js";
import { withTimeout } from "../lib/lifecycle/with-timeout.js";
import type { Broker, Delivery } from "./broker.js";
import {
  parseCloudEvent,
  toWidgetEvent,
  type CloudEvent,
} from "./cloud-event.js";
import type { DeadLetterClass, DeadLetterStore } from "./dead-letters.js";
import type { Attempt, EventKey, Inbox } from "./inbox.js";
import { Lanes } from "./lanes.js";
import { OutageGate } from "./outage.js";
import {
  ATTEMPT_TIMEOUT_MS,
  MAX_ATTEMPTS,
  retryDelayMs,
} from "./retry-policy.js";
import { ServiceError } from "../core/service-error.js";

/** Redelivery delay when the dead-letter store does not accept a message. */
const DEAD_LETTER_RETRY_MS = 1_000;

export type ConsumerOptions = Readonly<{
  /** A part of the inbox key. A new name applies every old event again. */
  name: string;
  concurrency: number;
  broker: Broker;
  processor: EventProcessor;
  inbox: Inbox;
  deadLetters: DeadLetterStore;
  clock: Clock;
  random: () => number;
  instruments: Instruments;
  logger: Logger;
}>;

export type ConsumerSignals = Readonly<{
  /** Stops new deliveries. */
  intake: AbortSignal;
  /** Cancels the attempts that are still running. */
  attempts: AbortSignal;
}>;

type Parsed = Readonly<{
  envelope: CloudEvent;
  event: WidgetEvent;
  key: EventKey;
}>;

export class Consumer {
  readonly #options: ConsumerOptions;
  readonly #outage: OutageGate;
  readonly #lanes = new Lanes();
  readonly #inFlight = new Set<Promise<void>>();

  constructor(options: ConsumerOptions) {
    this.#options = options;
    this.#outage = new OutageGate(options.inbox, options.logger);
  }

  /** False during an outage. Readiness reports it. */
  isAvailable(): boolean {
    return !this.#outage.isPaused();
  }

  /** Resolves after the intake stopped and every accepted delivery settled. */
  async run(signals: ConsumerSignals): Promise<void> {
    const isActive = (): boolean => !signals.intake.aborted;
    while (isActive()) {
      await this.#consume(signals);
      await Promise.all(this.#inFlight);
      if (!isActive()) return;
      if (this.isAvailable()) throw new ServiceError("the subscription ended");
      await this.#outage.waitForRecovery(signals.intake);
    }
  }

  /** Takes deliveries until the intake stops or an outage starts. */
  async #consume({ intake, attempts }: ConsumerSignals): Promise<void> {
    const { broker, concurrency } = this.#options;
    const stop = AbortSignal.any([intake, this.#outage.pauseSignal]);
    for await (const delivery of broker.subscribe(stop)) {
      const task = this.#handle(delivery, attempts).finally(() => {
        this.#inFlight.delete(task);
      });
      this.#inFlight.add(task);
      if (this.#inFlight.size >= concurrency) {
        await Promise.race(this.#inFlight);
      }
    }
  }

  async #handle(delivery: Delivery, shutdown: AbortSignal): Promise<void> {
    const { instruments } = this.#options;
    const parsed = parseDelivery(delivery, this.#options.name);
    if (parsed instanceof Error) {
      await instruments.process("unknown", undefined, () =>
        this.#settle(delivery, () =>
          this.#deadLetter(delivery, "invalid", parsed, 0),
        ),
      );
      return;
    }
    const { type, traceparent, tenantid, subject } = parsed.envelope;
    await this.#lanes.run(JSON.stringify([tenantid, subject]), () =>
      instruments.process(type, traceparent, () =>
        this.#settle(delivery, () => this.#attempt(delivery, parsed, shutdown)),
      ),
    );
  }

  /**
   * The broker delivers a message again when its settlement fails. That is not
   * an attempt, because the work of this delivery already has a result.
   */
  async #settle(
    delivery: Delivery,
    work: () => Promise<ProcessOutcome>,
  ): Promise<ProcessOutcome> {
    try {
      return await work();
    } catch (error: unknown) {
      const fields = { ...errorFields(error), message_id: delivery.messageId };
      this.#options.logger.error(fields, "message settlement failed");
      return "ack_failed";
    }
  }

  async #attempt(
    delivery: Delivery,
    { event, key }: Parsed,
    shutdown: AbortSignal,
  ): Promise<ProcessOutcome> {
    const { inbox, processor } = this.#options;
    if (this.#outage.isPaused()) return this.#returnInOutage(delivery);
    let attempt: Attempt;
    try {
      attempt = await inbox.beginAttempt(key);
    } catch (error: unknown) {
      this.#outage.begin(error);
      return this.#returnInOutage(delivery);
    }
    if (attempt === "applied") return acknowledge(delivery, "duplicate");
    if (attempt > MAX_ATTEMPTS) {
      const crashed = new ServiceError(
        "the process stopped during the last attempt",
      );
      return this.#deadLetter(delivery, "exhausted", crashed, MAX_ATTEMPTS);
    }
    let outcome: ProcessOutcome;
    try {
      outcome = await withTimeout(ATTEMPT_TIMEOUT_MS, shutdown, (signal) =>
        inbox.applyOnce(
          key,
          (projection) => processor.process(event, projection, signal),
          signal,
        ),
      );
    } catch (error: unknown) {
      return this.#fail(delivery, key, attempt, error, shutdown);
    }
    return acknowledge(delivery, outcome);
  }

  async #fail(
    delivery: Delivery,
    key: EventKey,
    count: number,
    error: unknown,
    shutdown: AbortSignal,
  ): Promise<ProcessOutcome> {
    if (shutdown.aborted) return this.#returnAtShutdown(delivery, key);
    if (error instanceof PermanentError) {
      return this.#deadLetter(delivery, "permanent", error, count);
    }
    if (await this.#outage.confirm(error)) {
      this.#outage.takeBackLater(key);
      return this.#returnInOutage(delivery);
    }
    const delayMs = retryDelayMs(count, this.#options.random);
    if (delayMs === undefined) {
      return this.#deadLetter(delivery, "exhausted", error, count);
    }
    this.#options.logger.warn(
      {
        ...errorFields(error),
        message_id: delivery.messageId,
        attempt: count,
        delay_ms: delayMs,
      },
      "message will be retried",
    );
    await delivery.retryAfter(delayMs);
    return "retry";
  }

  async #returnAtShutdown(
    delivery: Delivery,
    key: EventKey,
  ): Promise<ProcessOutcome> {
    try {
      await this.#options.inbox.takeBackAttempt(key);
    } catch (error: unknown) {
      this.#options.logger.warn(errorFields(error), "attempt not taken back");
    }
    await delivery.release();
    return "released";
  }

  async #returnInOutage(delivery: Delivery): Promise<ProcessOutcome> {
    await delivery.release();
    return "outage";
  }

  async #deadLetter(
    delivery: Delivery,
    letterClass: DeadLetterClass,
    error: unknown,
    attempts: number,
  ): Promise<ProcessOutcome> {
    const { clock, deadLetters, logger } = this.#options;
    const fields = { ...errorFields(error), message_id: delivery.messageId };
    try {
      await deadLetters.add({
        messageId: delivery.messageId,
        body: delivery.body,
        class: letterClass,
        reason: fields.error_message,
        attempts,
        deadLetteredAt: clock.now(),
      });
    } catch (storeError: unknown) {
      // Do not acknowledge. The message would be lost.
      logger.error(errorFields(storeError), "dead-letter write failed");
      await delivery.retryAfter(DEAD_LETTER_RETRY_MS);
      return "retry";
    }
    logger.error({ ...fields, class: letterClass }, "message dead-lettered");
    await delivery.ack();
    return letterClass;
  }
}

async function acknowledge(
  delivery: Delivery,
  outcome: ProcessOutcome,
): Promise<ProcessOutcome> {
  await delivery.ack();
  return outcome;
}

function parseDelivery(delivery: Delivery, consumer: string): Parsed | Error {
  try {
    const envelope = parseCloudEvent(delivery.body);
    const key = { consumer, source: envelope.source, id: envelope.id };
    return { envelope, event: toWidgetEvent(envelope), key };
  } catch (error: unknown) {
    return error instanceof Error ? error : new ServiceError("invalid message");
  }
}
