import { randomUUIDv7 } from "node:crypto";

type Overrides = Readonly<Record<string, unknown>>;

export const WIDGET_ID = "0197a1b2-0000-7000-8000-000000000001";

/** A valid event. Overrides replace envelope members. */
export function buildEvent(overrides: Overrides = {}) {
  return {
    specversion: "1.0",
    id: randomUUIDv7(),
    source: "/widgets",
    type: "widgets.widget.created.v1",
    subject: WIDGET_ID,
    time: "2026-08-08T12:00:00Z",
    datacontenttype: "application/json",
    traceparent: "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01",
    tenantid: "tenant-1",
    data: { widgetId: WIDGET_ID, name: "Meter", version: 1 },
    ...overrides,
  };
}
