import type { Logger } from "pino";
import type { Clock } from "../core/clock.js";
import {
  PermanentError,
  type EventProcessor,
  type WidgetEvent,
} from "../core/events.js";
import type { Instruments, ProcessOutcome } from "../telemetry/instruments.js";
import { errorFields } from "../telemetry/logger.js";
import { withTimeout } from "../lib/lifecycle/timing.js";
import type { Broker, Delivery } from "./broker.js";
import {
  parseCloudEvent,
  toWidgetEvent,
  type CloudEvent,
} from "./cloud-event.js";
import type { DeadLetterClass, DeadLetterStore } from "./dead-letters.js";
import type { Inbox } from "./inbox.js";
import { Lanes } from "./lanes.js";
import { OutageGate } from "./outage.js";
import {
  ATTEMPT_TIMEOUT_MS,
  MAX_ATTEMPTS,
  retryDelayMs,
} from "./retry-policy.js";

/** Redelivery delay when the dead-letter store does not accept a message. */
const DEAD_LETTER_RETRY_MS = 1_000;

export type ConsumerOptions = Readonly<{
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

type Parsed = Readonly<{ envelope: CloudEvent; event: WidgetEvent }>;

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
      if (this.isAvailable()) throw new Error("the subscription ended");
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
    const parsed = parseDelivery(delivery);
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

  /** The broker delivers a message again when its settlement fails. */
  async #settle(
    delivery: Delivery,
    work: () => Promise<ProcessOutcome>,
  ): Promise<ProcessOutcome> {
    try {
      return await work();
    } catch (error: unknown) {
      const fields = { ...errorFields(error), message_id: delivery.messageId };
      this.#options.logger.error(fields, "message settlement failed");
      return "retry";
    }
  }

  async #attempt(
    delivery: Delivery,
    { envelope, event }: Parsed,
    shutdown: AbortSignal,
  ): Promise<ProcessOutcome> {
    const { inbox, processor } = this.#options;
    if (this.#outage.isPaused()) return this.#returnInOutage(delivery);
    let count: number;
    try {
      count = await inbox.beginAttempt(envelope);
    } catch (error: unknown) {
      this.#outage.begin(error);
      return this.#returnInOutage(delivery);
    }
    if (count > MAX_ATTEMPTS) {
      const crashed = new Error("the process stopped during the last attempt");
      return this.#deadLetter(delivery, "exhausted", crashed, MAX_ATTEMPTS);
    }
    try {
      const outcome = await withTimeout(
        ATTEMPT_TIMEOUT_MS,
        shutdown,
        (signal) =>
          inbox.applyOnce(envelope, () => processor.process(event, signal)),
      );
      await delivery.ack();
      return outcome;
    } catch (error: unknown) {
      return this.#fail(delivery, envelope, count, error, shutdown);
    }
  }

  async #fail(
    delivery: Delivery,
    envelope: CloudEvent,
    count: number,
    error: unknown,
    shutdown: AbortSignal,
  ): Promise<ProcessOutcome> {
    if (shutdown.aborted) {
      try {
        await this.#options.inbox.takeBackAttempt(envelope);
      } finally {
        await delivery.release();
      }
      return "released";
    }
    if (error instanceof PermanentError) {
      return this.#deadLetter(delivery, "permanent", error, count);
    }
    if (await this.#outage.confirm(error)) {
      this.#outage.takeBackLater(envelope);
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

function parseDelivery(delivery: Delivery): Parsed | Error {
  try {
    const envelope = parseCloudEvent(delivery.body);
    return { envelope, event: toWidgetEvent(envelope) };
  } catch (error: unknown) {
    return error instanceof Error ? error : new Error("invalid message");
  }
}
