-- One row per completed create request. The row commits with the widget, so a
-- key is never recorded for a write that did not happen.
CREATE TABLE idempotency_keys (
    tenant_id   TEXT        NOT NULL,
    key         TEXT        NOT NULL,
    fingerprint BYTEA       NOT NULL,
    widget_id   TEXT        NOT NULL,
    expires_at  TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (tenant_id, key),
    FOREIGN KEY (tenant_id, widget_id) REFERENCES widgets (tenant_id, id)
        ON DELETE CASCADE
        DEFERRABLE INITIALLY DEFERRED
);

CREATE INDEX idempotency_keys_expires_idx ON idempotency_keys (expires_at);
