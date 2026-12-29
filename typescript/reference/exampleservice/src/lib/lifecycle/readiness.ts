import type { Clock } from "../../core/clock.js";
import { settlesWithin } from "./timing.js";

const CHECK_TIMEOUT_MS = 1_000;
const CACHE_MS = 1_000;

export type ReadinessOptions = Readonly<{
  clock: Clock;
  /** Rejects or returns false while a required dependency is unavailable. */
  check: () => Promise<boolean>;
}>;

export class Readiness {
  readonly #options: ReadinessOptions;
  #accepting = false;
  #cached: Readonly<{ result: Promise<boolean>; until: number }> | undefined;

  constructor(options: ReadinessOptions) {
    this.#options = options;
  }

  open(): void {
    this.#accepting = true;
  }

  drain(): void {
    this.#accepting = false;
  }

  async isReady(): Promise<boolean> {
    if (!this.#accepting) return false;
    const now = this.#options.clock.now().getTime();
    if (this.#cached === undefined || now >= this.#cached.until) {
      this.#cached = { result: this.#check(), until: now + CACHE_MS };
    }
    const healthy = await this.#cached.result;
    // Drain may have started while the check ran.
    return healthy && this.#accepting;
  }

  async #check(): Promise<boolean> {
    try {
      const check = this.#options.check();
      return (await settlesWithin(check, CHECK_TIMEOUT_MS)) && (await check);
    } catch {
      return false;
    }
  }
}
