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
import { eventFields } from "./event-fields.js";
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

/** A delivery with the logger that names its event in every record. */
type Received = Readonly<{ delivery: Delivery; log: Logger }>;

type Work = Received & Readonly<{ event: WidgetEvent; key: EventKey }>;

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
    const { instruments, logger, name } = this.#options;
    let received = {
      delivery,
      log: logger.child({ message_id: delivery.messageId }),
    };
    let envelope: CloudEvent | undefined;
    let event: WidgetEvent;
    try {
      envelope = parseCloudEvent(delivery.body);
      received = { delivery, log: logger.child(eventFields(envelope)) };
      event = toWidgetEvent(envelope);
    } catch (error: unknown) {
      const reject = () => this.#deadLetter(received, "invalid", error, 0);
      await instruments.process("unknown", envelope?.traceparent, () =>
        this.#settle(received, reject),
      );
      return;
    }
    const { id, source, subject, tenantid, traceparent, type } = envelope;
    const work = { ...received, event, key: { consumer: name, source, id } };
    await this.#lanes.run(JSON.stringify([tenantid, subject]), () =>
      instruments.process(type, traceparent, () =>
        this.#settle(work, () => this.#attempt(work, shutdown)),
      ),
    );
  }

  /**
   * The broker delivers a message again when its settlement fails. That is not
   * an attempt, because the work of this delivery already has a result.
   */
  async #settle(
    { log }: Received,
    work: () => Promise<ProcessOutcome>,
  ): Promise<ProcessOutcome> {
    try {
      return await work();
    } catch (error: unknown) {
      log.error(errorFields(error), "message settlement failed");
      return "ack_failed";
    }
  }

  async #attempt(work: Work, shutdown: AbortSignal): Promise<ProcessOutcome> {
    const { delivery, event, key } = work;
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
      return this.#deadLetter(work, "exhausted", crashed, MAX_ATTEMPTS);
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
      return this.#fail(work, attempt, error, shutdown);
    }
    return acknowledge(delivery, outcome);
  }

  async #fail(
    work: Work,
    count: number,
    error: unknown,
    shutdown: AbortSignal,
  ): Promise<ProcessOutcome> {
    const { delivery, key, log } = work;
    if (shutdown.aborted) return this.#returnAtShutdown(work);
    if (error instanceof PermanentError) {
      return this.#deadLetter(work, "permanent", error, count);
    }
    if (await this.#outage.confirm(error)) {
      this.#outage.takeBackLater(key);
      return this.#returnInOutage(delivery);
    }
    const delayMs = retryDelayMs(count, this.#options.random);
    if (delayMs === undefined) {
      return this.#deadLetter(work, "exhausted", error, count);
    }
    log.warn(
      { ...errorFields(error), attempt: count, delay_ms: delayMs },
      "message will be retried",
    );
    await delivery.retryAfter(delayMs);
    return "retry";
  }

  async #returnAtShutdown({
    delivery,
    key,
    log,
  }: Work): Promise<ProcessOutcome> {
    try {
      await this.#options.inbox.takeBackAttempt(key);
    } catch (error: unknown) {
      log.warn(errorFields(error), "attempt not taken back");
    }
    await delivery.release();
    return "released";
  }

  async #returnInOutage(delivery: Delivery): Promise<ProcessOutcome> {
    await delivery.release();
    return "outage";
  }

  async #deadLetter(
    { delivery, log }: Received,
    letterClass: DeadLetterClass,
    error: unknown,
    attempts: number,
  ): Promise<ProcessOutcome> {
    const { clock, deadLetters, name } = this.#options;
    const fields = errorFields(error);
    try {
      await deadLetters.add({
        consumer: name,
        messageId: delivery.messageId,
        body: delivery.body,
        class: letterClass,
        reason: fields.error_message,
        attempts,
        deadLetteredAt: clock.now(),
      });
    } catch (storeError: unknown) {
      // Do not acknowledge. The message would be lost.
      log.error(errorFields(storeError), "dead-letter write failed");
      await delivery.retryAfter(DEAD_LETTER_RETRY_MS);
      return "retry";
    }
    log.error({ ...fields, class: letterClass }, "message dead-lettered");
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
