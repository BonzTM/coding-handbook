CREATE TABLE widgets (
    tenant_id  TEXT        NOT NULL,
    id         TEXT        NOT NULL,
    name       TEXT        NOT NULL,
    created_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (tenant_id, id)
);

-- Serves each list page as one index range scan.
CREATE INDEX widgets_tenant_created_idx ON widgets (tenant_id, created_at, id);
