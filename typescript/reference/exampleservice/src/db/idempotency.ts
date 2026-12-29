import type { Pool, PoolClient } from "pg";
import { idempotencyInProgress, idempotencyKeyReused } from "../core/errors.js";
import type {
  IdempotencyClaim,
  StoredResponse,
} from "../core/widget-repository.js";
import { parseIdempotencyRow } from "./rows.js";

const OPERATION = "widget.create";

type Scope = readonly [string, string, string, string];

/**
 * Locks the key for this transaction. Returns the stored response of an earlier
 * request, or undefined when the caller must do the work.
 */
export async function claimKey(
  client: PoolClient,
  tenantId: string,
  claim: IdempotencyClaim,
): Promise<StoredResponse | undefined> {
  const scope = scopeOf(tenantId, claim);
  await lockScope(client, scope);
  const result = await client.query<Record<string, unknown>>(
    `SELECT request_hash, response_status, response_body
     FROM idempotency_records
     WHERE tenant_id = $1 AND subject = $2 AND operation = $3
       AND idempotency_key = $4 AND expires_at > $5`,
    [...scope, claim.now],
  );
  const row = result.rows[0];
  if (row === undefined) return undefined;
  const stored = parseIdempotencyRow(row);
  if (stored.fingerprint !== claim.fingerprint) throw idempotencyKeyReused();
  return stored.response;
}

export async function storeResponse(
  client: PoolClient,
  tenantId: string,
  claim: IdempotencyClaim,
  response: StoredResponse,
): Promise<void> {
  await client.query(
    `INSERT INTO idempotency_records
       (tenant_id, subject, operation, idempotency_key,
        request_hash, response_status, response_body, expires_at)
     VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
     ON CONFLICT ON CONSTRAINT idempotency_records_pk DO UPDATE SET
       request_hash = EXCLUDED.request_hash,
       response_status = EXCLUDED.response_status,
       response_body = EXCLUDED.response_body,
       expires_at = EXCLUDED.expires_at`,
    [
      ...scopeOf(tenantId, claim),
      claim.fingerprint,
      response.status,
      response.body,
      claim.expiresAt,
    ],
  );
}

export async function purgeExpired(
  pool: Pool,
  now: Date,
  limit: number,
): Promise<number> {
  const result = await pool.query(
    `DELETE FROM idempotency_records
     WHERE (tenant_id, subject, operation, idempotency_key) IN (
       SELECT tenant_id, subject, operation, idempotency_key
       FROM idempotency_records
       WHERE expires_at <= $1
       ORDER BY expires_at
       LIMIT $2
       FOR UPDATE SKIP LOCKED
     )`,
    [now, limit],
  );
  return result.rowCount ?? 0;
}

function scopeOf(tenantId: string, claim: IdempotencyClaim): Scope {
  return [tenantId, claim.subject, OPERATION, claim.key];
}

async function lockScope(client: PoolClient, scope: Scope): Promise<void> {
  // JSON keeps the parts apart, so two scopes cannot build the same text.
  const result = await client.query<{ locked: unknown }>(
    "SELECT pg_try_advisory_xact_lock(hashtextextended($1, 0)) AS locked",
    [JSON.stringify(scope)],
  );
  if (result.rows[0]?.locked !== true) throw idempotencyInProgress();
}
