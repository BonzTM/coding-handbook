-- +goose Up
-- A deleted widget keeps its row, so an older event cannot create it again.
CREATE TABLE catalog_entries (
    tenant_id  TEXT        NOT NULL,
    widget_id  TEXT        NOT NULL,
    name       TEXT        NOT NULL,
    deleted    BOOLEAN     NOT NULL,
    changed_at TIMESTAMPTZ NOT NULL,
    PRIMARY KEY (tenant_id, widget_id)
);

-- +goose Down
DROP TABLE catalog_entries;
