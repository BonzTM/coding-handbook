CREATE TABLE widgets (
    id         UUID        PRIMARY KEY,
    tenant_id  TEXT        NOT NULL,
    name       TEXT        NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    CONSTRAINT widgets_tenant_name_key UNIQUE (tenant_id, name)
);

-- Serves each list page as one index range scan.
CREATE INDEX widgets_tenant_created_idx ON widgets (tenant_id, created_at, id);
