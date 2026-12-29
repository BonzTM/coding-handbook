import { http, HttpResponse } from "msw";
import { z } from "zod";
import type { Widget } from "../features/widgets/api/widget-schemas.js";

const createBodySchema = z.strictObject({
  name: z.string().min(1).max(100),
  description: z.string().max(500).nullable(),
});

const initialWidgets: readonly Widget[] = [
  {
    id: "0197a1b2-0000-7000-8000-000000000001",
    name: "Meter",
    description: "Measures throughput",
    createdAt: "2026-08-09T12:00:00.000Z",
    updatedAt: "2026-08-09T12:00:00.000Z",
    version: 1,
  },
  {
    id: "0197a1b2-0000-7000-8000-000000000002",
    name: "Gauge",
    description: null,
    createdAt: "2026-08-09T12:01:00.000Z",
    updatedAt: "2026-08-09T12:01:00.000Z",
    version: 1,
  },
];

let widgets = [...initialWidgets];
let responses = new Map<string, Widget>();

export function resetMockWidgets(): void {
  widgets = [...initialWidgets];
  responses = new Map();
}

/** Builds the shared error shape. */
export function problem(status: number, code: string, title: string) {
  return HttpResponse.json(
    {
      type: `/problems/${code.replaceAll("_", "-")}`,
      title,
      status,
      detail: title,
      code,
      requestId: "request-1",
    },
    { status, headers: { "content-type": "application/problem+json" } },
  );
}

export const handlers = [
  http.get("*/api/widgets", () =>
    HttpResponse.json({ items: widgets, nextCursor: null }),
  ),
  http.get("*/api/widgets/:id", ({ params }) => {
    const widget = widgets.find(({ id }) => id === params.id);
    return widget === undefined
      ? problem(404, "not_found", "Not found")
      : HttpResponse.json(widget);
  }),
  http.post("*/api/widgets", async ({ request }) => {
    const key = request.headers.get("idempotency-key");
    if (key === null) {
      return problem(400, "idempotency_key_invalid", "Invalid key");
    }
    const stored = responses.get(key);
    if (stored !== undefined) return HttpResponse.json(stored, { status: 201 });
    const parsed = createBodySchema.safeParse(await request.json());
    if (!parsed.success) {
      return problem(400, "validation_failed", "Validation failed");
    }
    const widget: Widget = {
      ...parsed.data,
      id: crypto.randomUUID(),
      createdAt: "2026-08-09T12:02:00.000Z",
      updatedAt: "2026-08-09T12:02:00.000Z",
      version: 1,
    };
    widgets = [...widgets, widget];
    responses.set(key, widget);
    return HttpResponse.json(widget, { status: 201 });
  }),
  http.delete("*/api/widgets/:id", ({ params }) => {
    widgets = widgets.filter(({ id }) => id !== params.id);
    return new HttpResponse(null, { status: 204 });
  }),
];
