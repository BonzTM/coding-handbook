import { z } from "zod";
import { DEFAULT_PAGE_SIZE } from "../core/widget-service.js";

const name = z.string().min(1).max(100);
const description = z.string().max(500).nullable();

export const widgetIdParamsSchema = z.strictObject({ id: z.uuid() });

export const createWidgetHeadersSchema = z.object({
  "idempotency-key": z.string().regex(/^[A-Za-z0-9._:-]{1,128}$/),
});

export const createWidgetBodySchema = z.strictObject({
  name,
  description: description.default(null),
});

export const updateWidgetBodySchema = z.strictObject({
  name,
  description,
  expectedVersion: z.int().positive(),
});

export const listWidgetsQuerySchema = z.strictObject({
  cursor: z.string().min(1).max(512).optional(),
  pageSize: z.coerce.number().int().min(1).default(DEFAULT_PAGE_SIZE),
});

export const widgetResponseSchema = z.object({
  id: z.uuid(),
  name: z.string(),
  description: z.string().nullable(),
  createdAt: z.iso.datetime(),
  updatedAt: z.iso.datetime(),
  version: z.int().positive(),
});

export const widgetPageResponseSchema = z.object({
  items: z.array(widgetResponseSchema),
  nextCursor: z.string().nullable(),
});

export const problemSchema = z.object({
  type: z.string(),
  title: z.string(),
  status: z.int(),
  detail: z.string(),
  code: z.string(),
  requestId: z.string(),
  errors: z
    .array(
      z.object({ field: z.string(), code: z.string(), message: z.string() }),
    )
    .optional(),
});

export type Problem = z.infer<typeof problemSchema>;
export type FieldError = NonNullable<Problem["errors"]>[number];
export type WidgetResponse = z.infer<typeof widgetResponseSchema>;

/** Every route can fail with the shared error shape. */
export const problemResponse = {
  description: "Error",
  content: { "application/problem+json": { schema: problemSchema } },
};
