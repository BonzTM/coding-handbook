-- name: RecordEvent :execrows
INSERT INTO inbox_events (source, id) VALUES ($1, $2) ON CONFLICT DO NOTHING;

-- name: PutEntry :execrows
INSERT INTO catalog_entries (tenant_id, widget_id, name, deleted, changed_at)
VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (tenant_id, widget_id) DO UPDATE
SET name = EXCLUDED.name, deleted = EXCLUDED.deleted, changed_at = EXCLUDED.changed_at
WHERE catalog_entries.changed_at < EXCLUDED.changed_at;

-- name: GetEntry :one
SELECT tenant_id, widget_id, name, deleted, changed_at
FROM catalog_entries
WHERE tenant_id = $1 AND widget_id = $2;

-- name: AddToOutbox :exec
INSERT INTO outbox_events (id, topic, body) VALUES ($1, $2, $3);

-- name: TryLockRelay :one
-- One relay runs at a time. With SKIP LOCKED instead, a second relay could
-- publish a later event of a subject first.
SELECT pg_try_advisory_xact_lock($1);

-- name: NextInOutbox :many
SELECT position, id, topic, body FROM outbox_events ORDER BY position LIMIT $1;

-- name: DeleteFromOutbox :exec
DELETE FROM outbox_events WHERE position = $1;

-- name: AddDeadLetter :exec
INSERT INTO dead_letters (topic, body, class, reason, attempts) VALUES ($1, $2, $3, $4, $5);

-- name: NextDeadLetters :many
SELECT position, topic, body FROM dead_letters ORDER BY position LIMIT $1 FOR UPDATE SKIP LOCKED;

-- name: DeleteDeadLetter :exec
DELETE FROM dead_letters WHERE position = $1;

-- name: Backlog :one
SELECT
    (SELECT count(*) FROM dead_letters) AS dead_letters,
    COALESCE(EXTRACT(EPOCH FROM now() - (SELECT min(created_at) FROM outbox_events)), 0)::float8 AS outbox_age_seconds;

-- name: PurgeInbox :execrows
DELETE FROM inbox_events
WHERE (source, id) IN (
    SELECT i.source, i.id FROM inbox_events AS i WHERE i.processed_at < $1 ORDER BY i.processed_at LIMIT $2
);
