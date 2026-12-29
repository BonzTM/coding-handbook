import type { PoolClient } from "pg";
import { z } from "zod";
import type {
  ProjectedWidget,
  WidgetProjection,
} from "../core/widget-projection.js";

const rowSchema = z.strictObject({
  name: z.string(),
  deleted: z.boolean(),
  version: z.int().positive(),
});

/** Belongs to one transaction, because it holds the client of that transaction. */
export class PostgresProjection implements WidgetProjection {
  readonly #client: PoolClient;

  constructor(client: PoolClient) {
    this.#client = client;
  }

  async find(
    tenantId: string,
    widgetId: string,
  ): Promise<ProjectedWidget | undefined> {
    const { rows } = await this.#client.query<Record<string, unknown>>(
      `SELECT name, deleted, version FROM widget_projections
       WHERE tenant_id = $1 AND widget_id = $2 FOR UPDATE`,
      [tenantId, widgetId],
    );
    return rowSchema.optional().parse(rows[0]);
  }

  async save(
    tenantId: string,
    widgetId: string,
    { name, deleted, version }: ProjectedWidget,
  ): Promise<void> {
    // The version check covers two first events that arrive at the same time.
    await this.#client.query(
      `INSERT INTO widget_projections AS stored
         (tenant_id, widget_id, name, deleted, version)
       VALUES ($1, $2, $3, $4, $5)
       ON CONFLICT (tenant_id, widget_id) DO UPDATE
       SET name = EXCLUDED.name, deleted = EXCLUDED.deleted,
           version = EXCLUDED.version
       WHERE stored.version < EXCLUDED.version`,
      [tenantId, widgetId, name, deleted, version],
    );
  }
}
