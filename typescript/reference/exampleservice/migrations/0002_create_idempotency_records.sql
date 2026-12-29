-- Up Migration
-- A row exists only for a finished request. The claim is an advisory lock.
CREATE TABLE idempotency_records (
  tenant_id TEXT NOT NULL,
  subject TEXT NOT NULL,
  operation TEXT NOT NULL,
  idempotency_key TEXT NOT NULL,
  request_hash TEXT NOT NULL,
  response_status SMALLINT NOT NULL,
  response_body TEXT NOT NULL,
  expires_at TIMESTAMPTZ NOT NULL,
  CONSTRAINT idempotency_records_pk
    PRIMARY KEY (tenant_id, subject, operation, idempotency_key),
  CONSTRAINT idempotency_records_success_only
    CHECK (response_status BETWEEN 200 AND 299)
);

CREATE INDEX idempotency_records_expires_at_idx
  ON idempotency_records (expires_at);

-- Down Migration
DROP TABLE idempotency_records;
