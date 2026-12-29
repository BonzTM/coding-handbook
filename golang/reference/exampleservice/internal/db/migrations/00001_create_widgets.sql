-- +goose Up
CREATE TABLE widgets (
    id         UUID        PRIMARY KEY,
    tenant_id  TEXT        NOT NULL,
    name       TEXT        NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    CONSTRAINT widgets_tenant_name_key UNIQUE (tenant_id, name)
);

-- The list query filters by tenant and resumes after (created_at, id).
CREATE INDEX widgets_tenant_created_id_idx ON widgets (tenant_id, created_at, id);

-- +goose Down
DROP TABLE widgets;
