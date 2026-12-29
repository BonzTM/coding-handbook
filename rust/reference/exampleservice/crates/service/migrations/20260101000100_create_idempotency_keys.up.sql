-- One row per completed write, with the reply for a retry. The row commits with
-- the write, so a key is never recorded for a write that did not happen.
CREATE TABLE idempotency_keys (
    tenant_id         TEXT        NOT NULL,
    subject           TEXT        NOT NULL,
    operation         TEXT        NOT NULL,
    key               TEXT        NOT NULL,
    fingerprint       BYTEA       NOT NULL,
    response_status   INTEGER     NOT NULL,
    response_location TEXT        NOT NULL,
    response_body     BYTEA       NOT NULL,
    expires_at        TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (tenant_id, subject, operation, key)
);

-- Serves the purge.
CREATE INDEX idempotency_keys_expires_idx ON idempotency_keys (expires_at);
