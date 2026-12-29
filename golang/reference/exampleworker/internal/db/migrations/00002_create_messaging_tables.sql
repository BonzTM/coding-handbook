-- +goose Up
-- One row per consumer and event. Without the consumer, the second consumer of a
-- database would take the event for a duplicate. attempts is written before the
-- work. processed_at is written in the transaction of the work.
CREATE TABLE inbox_events (
    consumer     TEXT        NOT NULL,
    source       TEXT        NOT NULL,
    id           TEXT        NOT NULL,
    attempts     INTEGER     NOT NULL,
    seen_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    processed_at TIMESTAMPTZ,
    PRIMARY KEY (consumer, source, id)
);
CREATE INDEX inbox_events_seen_at_idx ON inbox_events (seen_at);

-- One row per event that waits for its publish. The relay deletes sent rows.
-- refusals counts how often the broker answered and refused the row.
CREATE TABLE outbox_events (
    position   BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    id         TEXT        NOT NULL UNIQUE,
    topic      TEXT        NOT NULL,
    body       BYTEA       NOT NULL,
    refusals   INTEGER     NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- One row per message that the consumer or the relay gave up on.
CREATE TABLE dead_letters (
    position   BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    topic      TEXT        NOT NULL,
    body       BYTEA       NOT NULL,
    class      TEXT        NOT NULL,
    reason     TEXT        NOT NULL,
    attempts   INTEGER     NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- +goose Down
DROP TABLE dead_letters;
DROP TABLE outbox_events;
DROP TABLE inbox_events;
