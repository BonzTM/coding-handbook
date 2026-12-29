import type { Pool } from "pg";
import { createPool, type PoolSettings } from "./pool.js";

const TIMEOUT_MS = 1_000;

/**
 * Asks the database whether it answers, on a connection of its own. In the pool
 * of the requests, the check would wait behind them. A busy replica would then
 * look dead, and under load all replicas would leave the load balancer together.
 */
export class DatabaseCheck {
  readonly #pool: Pool;

  constructor(
    settings: Pick<PoolSettings, "url" | "applicationName" | "onIdleError">,
  ) {
    this.#pool = createPool({
      ...settings,
      poolSize: 1,
      timeoutMs: TIMEOUT_MS,
    });
  }

  /** Rejects while the database is unavailable. */
  async run(): Promise<void> {
    await this.#pool.query("SELECT 1");
  }

  close(): Promise<void> {
    return this.#pool.end();
  }
}
