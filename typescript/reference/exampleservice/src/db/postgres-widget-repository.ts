import { DatabaseError, type Pool, type PoolClient } from "pg";
import type { WidgetCursor } from "../core/cursor.js";
import {
  AppError,
  dependencyUnavailable,
  notFound,
  versionConflict,
  widgetNameTaken,
} from "../core/errors.js";
import type {
  CreateResult,
  IdempotencyClaim,
  OperationOptions,
  StoredResponse,
  WidgetRepository,
} from "../core/widget-repository.js";
import type { CreateWidget, UpdateWidget, Widget } from "../core/widget.js";
import type { WidgetId } from "../core/widget-id.js";
import { claimKey, purgeExpired, storeResponse } from "./idempotency.js";
import { parseWidgetRow } from "./rows.js";
import {
  CommitUnknownError,
  inTransaction,
  isConnectionLoss,
} from "./transaction.js";

type UnknownRow = Record<string, unknown>;

const COLUMNS = "id, name, description, created_at, updated_at, version";
const NAME_CONSTRAINT = "widgets_tenant_name_key";

export class PostgresWidgetRepository implements WidgetRepository {
  readonly #pool: Pool;

  constructor(pool: Pool) {
    this.#pool = pool;
  }

  create(
    tenantId: string,
    input: CreateWidget,
    claim: IdempotencyClaim,
    respond: (widget: Widget) => StoredResponse,
    { signal }: OperationOptions,
  ): Promise<CreateResult> {
    return translateErrors(signal, () =>
      inTransaction(this.#pool, signal, async (client) => {
        const replay = await claimKey(client, tenantId, claim);
        if (replay !== undefined) {
          return { response: replay, created: undefined };
        }
        const created = await insertWidget(client, tenantId, input);
        const response = respond(created);
        await storeResponse(client, tenantId, claim, response);
        return { response, created };
      }),
    );
  }

  // `pg` takes no signal. A read checks it again after the query, so a late
  // result does not become a success.
  get(
    tenantId: string,
    id: WidgetId,
    { signal }: OperationOptions,
  ): Promise<Widget | undefined> {
    return translateErrors(signal, async () => {
      const result = await this.#pool.query<UnknownRow>(
        `SELECT ${COLUMNS} FROM widgets WHERE tenant_id = $1 AND id = $2`,
        [tenantId, id],
      );
      signal.throwIfAborted();
      const row = result.rows[0];
      return row === undefined ? undefined : parseWidgetRow(row);
    });
  }

  list(
    tenantId: string,
    cursor: WidgetCursor | undefined,
    limit: number,
    { signal }: OperationOptions,
  ): Promise<readonly Widget[]> {
    const after = cursor === undefined ? "" : "AND (created_at, id) > ($3, $4)";
    const position = cursor === undefined ? [] : [cursor.createdAt, cursor.id];
    return translateErrors(signal, async () => {
      const result = await this.#pool.query<UnknownRow>(
        `SELECT ${COLUMNS} FROM widgets WHERE tenant_id = $1 ${after}
         ORDER BY created_at, id LIMIT $2`,
        [tenantId, limit, ...position],
      );
      signal.throwIfAborted();
      return result.rows.map(parseWidgetRow);
    });
  }

  // A single statement commits by itself. Its result is final, so neither
  // update nor delete checks the signal afterwards.
  update(
    tenantId: string,
    id: WidgetId,
    input: UpdateWidget,
    options: OperationOptions,
  ): Promise<Widget> {
    const { name, description, updatedAt, expectedVersion } = input;
    return translateWriteErrors(options.signal, async () => {
      const result = await this.#pool.query<UnknownRow>(
        `UPDATE widgets
         SET name = $3, description = $4, updated_at = $5, version = version + 1
         WHERE tenant_id = $1 AND id = $2 AND version = $6
         RETURNING ${COLUMNS}`,
        [tenantId, id, name, description, updatedAt, expectedVersion],
      );
      const row = result.rows[0];
      if (row !== undefined) return parseWidgetRow(row);
      const current = await this.get(tenantId, id, options);
      throw current === undefined ? notFound() : versionConflict();
    });
  }

  delete(
    tenantId: string,
    id: WidgetId,
    { signal }: OperationOptions,
  ): Promise<void> {
    return translateWriteErrors(signal, async () => {
      const result = await this.#pool.query(
        "DELETE FROM widgets WHERE tenant_id = $1 AND id = $2",
        [tenantId, id],
      );
      if (result.rowCount !== 1) throw notFound();
    });
  }

  purgeExpiredRecords(now: Date, limit: number): Promise<number> {
    return purgeExpired(this.#pool, now, limit);
  }
}

async function insertWidget(
  client: PoolClient,
  tenantId: string,
  input: CreateWidget,
): Promise<Widget> {
  const result = await client.query<UnknownRow>(
    `INSERT INTO widgets
       (tenant_id, id, name, description, created_at, updated_at, version)
     VALUES ($1, $2, $3, $4, $5, $5, 1)
     RETURNING ${COLUMNS}`,
    [tenantId, input.id, input.name, input.description, input.createdAt],
  );
  return parseWidgetRow(result.rows[0]);
}

async function translateErrors<T>(
  signal: AbortSignal,
  operation: () => Promise<T>,
): Promise<T> {
  signal.throwIfAborted();
  try {
    return await operation();
  } catch (error: unknown) {
    throw toAppError(error, signal);
  }
}

/** For one statement that commits by itself. A lost connection hides its result. */
async function translateWriteErrors<T>(
  signal: AbortSignal,
  operation: () => Promise<T>,
): Promise<T> {
  signal.throwIfAborted();
  try {
    return await operation();
  } catch (error: unknown) {
    if (!(error instanceof AppError) && isConnectionLoss(error)) {
      throw dependencyUnavailable(error, true);
    }
    throw toAppError(error, signal);
  }
}

function toAppError(error: unknown, signal: AbortSignal): unknown {
  if (error instanceof AppError) return error;
  if (signal.aborted && error === signal.reason) return error;
  if (error instanceof DatabaseError && error.constraint === NAME_CONSTRAINT) {
    return widgetNameTaken();
  }
  return dependencyUnavailable(error, error instanceof CommitUnknownError);
}
