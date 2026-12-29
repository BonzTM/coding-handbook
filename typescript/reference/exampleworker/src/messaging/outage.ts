import type { Logger } from "pino";
import { delay, settlesWithin } from "../lib/lifecycle/timing.js";
import { errorFields } from "../telemetry/logger.js";
import type { EventKey, Inbox } from "./inbox.js";

const CHECK_TIMEOUT_MS = 1_000;
const FIRST_WAIT_MS = 1_000;
const LONGEST_WAIT_MS = 60_000;

/**
 * Tells an outage of the consumer's database from the failure of one message.
 * An outage pauses the consumer and does not count as an attempt.
 */
export class OutageGate {
  readonly #inbox: Inbox;
  readonly #logger: Logger;
  /** Attempts to take back when the database answers again. */
  readonly #uncounted: EventKey[] = [];
  #pause = new AbortController();

  constructor(inbox: Inbox, logger: Logger) {
    this.#inbox = inbox;
    this.#logger = logger;
  }

  /** Aborts when an outage starts. Each recovery creates a new signal. */
  get pauseSignal(): AbortSignal {
    return this.#pause.signal;
  }

  isPaused(): boolean {
    return this.#pause.signal.aborted;
  }

  /** Checks once. Returns true, and pauses, when the database is unavailable. */
  async confirm(cause: unknown): Promise<boolean> {
    if (this.isPaused()) return true;
    if (await this.#answers()) return false;
    this.begin(cause);
    return true;
  }

  begin(cause: unknown): void {
    if (this.isPaused()) return;
    this.#pause.abort();
    this.#logger.error(errorFields(cause), "consumer paused by an outage");
  }

  takeBackLater(event: EventKey): void {
    this.#uncounted.push(event);
  }

  /** Waits without a limit, because an outage must never drop a message. */
  async waitForRecovery(signal: AbortSignal): Promise<void> {
    let waitMs = FIRST_WAIT_MS;
    const isActive = (): boolean => !signal.aborted;
    while (isActive()) {
      await delay(waitMs, signal);
      if (isActive() && (await this.#recover())) return;
      waitMs = Math.min(waitMs * 2, LONGEST_WAIT_MS);
    }
  }

  async #recover(): Promise<boolean> {
    if (!(await this.#answers())) return false;
    try {
      for (const event of [...this.#uncounted]) {
        await this.#inbox.takeBackAttempt(event);
        this.#uncounted.shift();
      }
    } catch {
      return false;
    }
    this.#pause = new AbortController();
    this.#logger.info("consumer resumed after an outage");
    return true;
  }

  async #answers(): Promise<boolean> {
    try {
      return await settlesWithin(this.#inbox.check(), CHECK_TIMEOUT_MS);
    } catch {
      return false;
    }
  }
}
