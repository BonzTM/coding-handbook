-- +goose Up
-- One row per completed write. The row commits in the same transaction as the
-- write, so a row without a response cannot exist.
CREATE TABLE idempotency_keys (
    tenant_id       TEXT        NOT NULL,
    subject         TEXT        NOT NULL,
    operation       TEXT        NOT NULL,
    idempotency_key TEXT        NOT NULL,
    request_hash    BYTEA       NOT NULL,
    response_status INTEGER     NOT NULL,
    response_body   BYTEA       NOT NULL,
    expires_at      TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (tenant_id, subject, operation, idempotency_key)
);

-- The purge deletes by expiry.
CREATE INDEX idempotency_keys_expires_at_idx ON idempotency_keys (expires_at);

-- +goose Down
DROP TABLE idempotency_keys;
