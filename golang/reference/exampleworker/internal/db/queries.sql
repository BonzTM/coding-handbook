-- name: CountAttempt :one
INSERT INTO inbox_events (consumer, source, id, attempts) VALUES ($1, $2, $3, 1)
ON CONFLICT (consumer, source, id) DO UPDATE SET attempts = inbox_events.attempts + 1
RETURNING attempts, (processed_at IS NOT NULL)::boolean AS processed;

-- name: TakeBackAttempt :exec
UPDATE inbox_events SET attempts = attempts - 1
WHERE consumer = $1 AND source = $2 AND id = $3 AND attempts > 0 AND processed_at IS NULL;

-- name: ResetAttempts :exec
UPDATE inbox_events SET attempts = 0 WHERE consumer = $1 AND source = $2 AND id = $3;

-- name: MarkProcessed :execrows
-- A second delivery that runs at the same time waits here for the first one.
-- The insert covers an event without a count, so it is never taken for a
-- duplicate.
INSERT INTO inbox_events (consumer, source, id, attempts, processed_at) VALUES ($1, $2, $3, 0, now())
ON CONFLICT (consumer, source, id) DO UPDATE SET processed_at = now()
WHERE inbox_events.processed_at IS NULL;

-- name: PutEntry :execrows
INSERT INTO catalog_entries (tenant_id, widget_id, version, name, deleted)
VALUES ($1, $2, $3, $4, $5)
ON CONFLICT (tenant_id, widget_id) DO UPDATE
SET version = EXCLUDED.version, name = EXCLUDED.name, deleted = EXCLUDED.deleted
WHERE catalog_entries.version < EXCLUDED.version;

-- name: AddToOutbox :exec
INSERT INTO outbox_events (id, topic, body) VALUES ($1, $2, $3);

-- name: TryLockRelay :one
-- One relay runs at a time. With SKIP LOCKED instead, a second relay could
-- publish a later event of a subject first.
SELECT pg_try_advisory_xact_lock($1);

-- name: LimitIdleTime :exec
-- This transaction only. The limit of the pool would end the session while the
-- broker is slow, and PostgreSQL would undo the deletions and the refusals.
SELECT set_config('idle_in_transaction_session_timeout', sqlc.arg(milliseconds)::text, true);

-- name: NextInOutbox :many
SELECT position, id, topic, body FROM outbox_events ORDER BY position LIMIT $1;

-- name: DeleteFromOutbox :exec
DELETE FROM outbox_events WHERE position = $1;

-- name: CountRefusal :one
UPDATE outbox_events SET refusals = refusals + 1 WHERE position = $1 RETURNING refusals;

-- name: AddDeadLetter :exec
INSERT INTO dead_letters (topic, body, class, reason, attempts) VALUES ($1, $2, $3, $4, $5);

-- name: NextDeadLetters :many
-- At most one, behind the last one that the redrive looked at.
SELECT position, topic, body FROM dead_letters WHERE position > sqlc.arg(after)
ORDER BY position LIMIT 1 FOR UPDATE SKIP LOCKED;

-- name: DeleteDeadLetter :exec
DELETE FROM dead_letters WHERE position = $1;

-- name: Backlog :one
SELECT
    (SELECT count(*) FROM dead_letters) AS dead_letters,
    COALESCE(EXTRACT(EPOCH FROM now() - (SELECT min(created_at) FROM outbox_events)), 0)::float8 AS outbox_age_seconds;

-- name: PurgeInbox :execrows
DELETE FROM inbox_events
WHERE (consumer, source, id) IN (
    SELECT i.consumer, i.source, i.id FROM inbox_events AS i WHERE i.seen_at < $1 ORDER BY i.seen_at LIMIT $2
);
