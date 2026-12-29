import { z } from "zod";

// Responses use z.object, which drops unknown members. The service can add a
// property without a break in this application.
export const widgetSchema = z.object({
  id: z.uuid(),
  name: z.string(),
  description: z.string().nullable(),
  createdAt: z.iso.datetime(),
  updatedAt: z.iso.datetime(),
  version: z.int(),
});

export const widgetPageSchema = z.object({
  items: z.array(widgetSchema),
  nextCursor: z.string().nullable(),
});

export const createWidgetFormSchema = z.object({
  name: z
    .string()
    .trim()
    .min(1, "Enter a widget name")
    .max(100, "Use 100 characters or fewer"),
  description: z.string().trim().max(500, "Use 500 characters or fewer"),
});

export type Widget = z.output<typeof widgetSchema>;
export type WidgetPage = z.output<typeof widgetPageSchema>;
export type CreateWidgetForm = z.output<typeof createWidgetFormSchema>;
export type CreateWidgetInput = Readonly<{
  /** Stays the same for every attempt to create the same widget. */
  idempotencyKey: string;
  name: string;
  description: string | null;
}>;
