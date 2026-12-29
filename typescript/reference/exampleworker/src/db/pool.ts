import { Pool } from "pg";

export type PoolSettings = Readonly<{
  url: string;
  applicationName: string;
  poolSize: number;
  timeoutMs: number;
  /** PostgreSQL closed an idle connection, for example during a failover. */
  onIdleError: (error: Error) => void;
}>;

export function createPool(settings: PoolSettings): Pool {
  const pool = new Pool({
    connectionString: settings.url,
    application_name: settings.applicationName,
    max: settings.poolSize,
    connectionTimeoutMillis: settings.timeoutMs,
    idleTimeoutMillis: 30_000,
    statement_timeout: settings.timeoutMs,
    query_timeout: settings.timeoutMs + 1_000,
    lock_timeout: Math.min(settings.timeoutMs, 1_000),
    idle_in_transaction_session_timeout: settings.timeoutMs,
  });
  // Without a listener, Node treats this event as an uncaught error and exits.
  pool.on("error", settings.onIdleError);
  return pool;
}
