-- One row per event and consumer. attempts is written before the work.
-- settled_at is written in the transaction of the change or the dead letter.
CREATE TABLE inbox_events (
    consumer   TEXT        NOT NULL,
    source     TEXT        NOT NULL,
    id         TEXT        NOT NULL,
    attempts   INTEGER     NOT NULL,
    seen_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    settled_at TIMESTAMPTZ,
    PRIMARY KEY (consumer, source, id)
);

CREATE INDEX inbox_events_seen_idx ON inbox_events (seen_at);

-- One row per event that waits to be published. The relay deletes sent rows.
CREATE TABLE outbox_events (
    position   BIGINT      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    id         TEXT        NOT NULL UNIQUE,
    topic      TEXT        NOT NULL,
    subject    TEXT        NOT NULL,
    body       BYTEA       NOT NULL,
    refusals   INTEGER     NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- One row per message that needs an operator.
CREATE TABLE dead_letters (
    position   BIGINT      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    -- Service that parked the message. Only its own redrive takes it.
    consumer   TEXT        NOT NULL,
    topic      TEXT        NOT NULL,
    body       BYTEA       NOT NULL,
    class      TEXT        NOT NULL CHECK (class IN ('invalid', 'permanent', 'exhausted')),
    reason     TEXT        NOT NULL,
    source     TEXT,
    event_id   TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
