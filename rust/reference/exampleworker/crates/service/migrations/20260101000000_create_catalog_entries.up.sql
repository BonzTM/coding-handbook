-- A deleted widget keeps its row and its version, so an older event cannot
-- create it again.
CREATE TABLE catalog_entries (
    tenant_id TEXT   NOT NULL,
    widget_id TEXT   NOT NULL,
    version   BIGINT NOT NULL,
    name      TEXT,
    PRIMARY KEY (tenant_id, widget_id)
);
