import { z } from "zod";
import type { StoredResponse } from "../core/widget-repository.js";
import { parseWidgetId } from "../core/widget-id.js";
import type { Widget } from "../core/widget.js";

const widgetRowSchema = z.strictObject({
  id: z.uuid(),
  name: z.string().min(1).max(100),
  description: z.string().max(500).nullable(),
  created_at: z.date(),
  updated_at: z.date(),
  version: z.int().positive(),
});

const idempotencyRowSchema = z.strictObject({
  request_hash: z.string(),
  response_status: z.int(),
  response_body: z.string(),
});

export type IdempotencyRecord = Readonly<{
  fingerprint: string;
  response: StoredResponse;
}>;

export function parseWidgetRow(input: unknown): Widget {
  const row = widgetRowSchema.parse(input);
  return {
    id: parseWidgetId(row.id),
    name: row.name,
    description: row.description,
    createdAt: row.created_at,
    updatedAt: row.updated_at,
    version: row.version,
  };
}

export function parseIdempotencyRow(input: unknown): IdempotencyRecord {
  const row = idempotencyRowSchema.parse(input);
  return {
    fingerprint: row.request_hash,
    response: { status: row.response_status, body: row.response_body },
  };
}
