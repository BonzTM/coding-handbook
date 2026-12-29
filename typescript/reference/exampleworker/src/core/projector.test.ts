import { describe, expect, it } from "vitest";
import type { WidgetEvent } from "./events.js";
import { WidgetProjector } from "./projector.js";

const { signal } = new AbortController();
const fact = { widgetId: "widget-1", tenantId: "tenant-1" };
const created: WidgetEvent = {
  ...fact,
  kind: "created",
  name: "Meter",
  version: 1,
};
const deleted: WidgetEvent = { ...fact, kind: "deleted", version: 2 };

async function project(...events: readonly WidgetEvent[]) {
  const projector = new WidgetProjector();
  for (const event of events) await projector.process(event, signal);
  return projector;
}

describe("WidgetProjector", () => {
  it("applies events in order", async () => {
    const projector = await project(created, deleted);

    expect(projector.get("tenant-1", "widget-1")).toEqual({
      name: "Meter",
      deleted: true,
      version: 2,
    });
  });

  it("does not bring back a deleted widget when the create is late", async () => {
    const projector = await project(deleted, created);

    expect(projector.get("tenant-1", "widget-1")).toMatchObject({
      deleted: true,
    });
  });

  it("separates tenants", async () => {
    const projector = await project(created);

    expect(projector.get("tenant-2", "widget-1")).toBeUndefined();
  });
});
