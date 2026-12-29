import { DatabaseError, type Pool, type PoolClient } from "pg";
import { ServiceError } from "../core/service-error.js";

/** The connection broke during COMMIT. The write may exist. */
export class CommitUnknownError extends ServiceError {
  override readonly name = "CommitUnknownError";
}

export async function inTransaction<T>(
  pool: Pool,
  signal: AbortSignal,
  operation: (client: PoolClient) => Promise<T>,
): Promise<T> {
  signal.throwIfAborted();
  const client = await pool.connect();
  let broken: Error | undefined;
  // The pool listens only to idle clients. When the connection of this client
  // breaks, the running query rejects, and the client also emits an event that
  // ends the process when nobody listens.
  const onConnectionError = (error: Error): void => {
    broken = error;
  };
  client.on("error", onConnectionError);
  try {
    await client.query("BEGIN");
    const value = await operation(client);
    // The last point where cancellation is safe. After COMMIT the write exists.
    signal.throwIfAborted();
    await commit(client);
    return value;
  } catch (error: unknown) {
    broken ??= await rollBack(client);
    throw error;
  } finally {
    // A client that cannot roll back must not return to the pool.
    client.release(broken);
    client.off("error", onConnectionError);
  }
}

async function commit(client: PoolClient): Promise<void> {
  try {
    await client.query("COMMIT");
  } catch (error: unknown) {
    // PostgreSQL answered, so the transaction did not commit.
    if (!isConnectionLoss(error)) throw error;
    throw new CommitUnknownError("the commit result is unknown", {
      cause: error,
    });
  }
}

/** Class 57P is an administrator shutdown or a crash. */
export function isConnectionLoss(error: unknown): boolean {
  return (
    !(error instanceof DatabaseError) || error.code?.startsWith("57P") === true
  );
}

async function rollBack(client: PoolClient): Promise<Error | undefined> {
  try {
    await client.query("ROLLBACK");
    return undefined;
  } catch (error: unknown) {
    return error instanceof Error
      ? error
      : new ServiceError("rollback failed", { cause: error });
  }
}
