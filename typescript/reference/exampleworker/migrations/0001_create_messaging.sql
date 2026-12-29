-- Up Migration
CREATE TABLE widget_projections (
  tenant_id text NOT NULL,
  widget_id uuid NOT NULL,
  name text NOT NULL,
  deleted boolean NOT NULL,
  version integer NOT NULL,
  PRIMARY KEY (tenant_id, widget_id)
);

-- One row for each event and consumer. It counts the attempts, and applied_at
-- commits together with the effect.
CREATE TABLE inbox_events (
  consumer text NOT NULL,
  source text NOT NULL,
  event_id text NOT NULL,
  attempts integer NOT NULL,
  applied_at timestamptz,
  PRIMARY KEY (consumer, source, event_id)
);

CREATE TABLE outbox_events (
  sequence bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  event_id text NOT NULL UNIQUE,
  event_type text NOT NULL,
  event_subject text NOT NULL,
  body text NOT NULL,
  refusals integer NOT NULL DEFAULT 0
);

CREATE TABLE dead_letters (
  message_id text PRIMARY KEY,
  body text NOT NULL,
  class text NOT NULL,
  reason text NOT NULL,
  attempts integer NOT NULL,
  dead_lettered_at timestamptz NOT NULL
);

-- Down Migration
DROP TABLE dead_letters;
DROP TABLE outbox_events;
DROP TABLE inbox_events;
DROP TABLE widget_projections;
