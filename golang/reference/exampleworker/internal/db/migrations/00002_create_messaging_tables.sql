-- +goose Up
-- One row per processed event. It commits with the change of the event.
CREATE TABLE inbox_events (
    source       TEXT        NOT NULL,
    id           TEXT        NOT NULL,
    processed_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (source, id)
);
CREATE INDEX inbox_events_processed_at_idx ON inbox_events (processed_at);

-- One row per event that waits for its publish. The relay deletes sent rows.
CREATE TABLE outbox_events (
    position   BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    id         TEXT        NOT NULL UNIQUE,
    topic      TEXT        NOT NULL,
    body       BYTEA       NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- One row per message that the consumer gave up on.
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
