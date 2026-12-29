-- name: CreateWidget :exec
INSERT INTO widgets (id, tenant_id, name, created_at)
VALUES ($1, $2, $3, $4);

-- name: GetWidget :one
SELECT id, tenant_id, name, created_at
FROM widgets
WHERE tenant_id = $1 AND id = $2;

-- name: ListFirstWidgets :many
SELECT id, tenant_id, name, created_at
FROM widgets
WHERE tenant_id = $1
ORDER BY created_at, id
LIMIT $2;

-- name: ListWidgetsAfter :many
SELECT id, tenant_id, name, created_at
FROM widgets
WHERE tenant_id = $1 AND (created_at, id) > (sqlc.arg(after_created_at)::timestamptz, sqlc.arg(after_id)::uuid)
ORDER BY created_at, id
LIMIT $2;

-- name: TryLockIdempotencyScope :one
-- The lock ends with the transaction, also after a crash or a lost connection.
SELECT pg_try_advisory_xact_lock($1);

-- name: GetIdempotencyRecord :one
SELECT request_hash, response_status, response_body
FROM idempotency_keys
WHERE tenant_id = $1 AND subject = $2 AND operation = $3 AND idempotency_key = $4 AND expires_at > now();

-- name: PutIdempotencyRecord :exec
-- An existing row can only be an expired one, because the caller holds the lock.
INSERT INTO idempotency_keys
    (tenant_id, subject, operation, idempotency_key, request_hash, response_status, response_body, expires_at)
VALUES ($1, $2, $3, $4, $5, $6, $7, now() + sqlc.arg(retention_seconds)::int * interval '1 second')
ON CONFLICT (tenant_id, subject, operation, idempotency_key) DO UPDATE
SET request_hash    = EXCLUDED.request_hash,
    response_status = EXCLUDED.response_status,
    response_body   = EXCLUDED.response_body,
    expires_at      = EXCLUDED.expires_at;

-- name: PurgeIdempotencyRecords :execrows
DELETE FROM idempotency_keys
WHERE (tenant_id, subject, operation, idempotency_key) IN (
    SELECT k.tenant_id, k.subject, k.operation, k.idempotency_key
    FROM idempotency_keys AS k
    WHERE k.expires_at <= now()
    ORDER BY k.expires_at
    LIMIT $1
);
