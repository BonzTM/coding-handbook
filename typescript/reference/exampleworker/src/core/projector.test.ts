import { describe, expect, it } from "vitest";
import type { WidgetEvent } from "./events.js";
import { MemoryProjection } from "../messaging/memory-projection.js";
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
  const projection = new MemoryProjection();
  const projector = new WidgetProjector();
  for (const event of events) {
    await projector.process(event, projection, signal);
  }
  return projection;
}

describe("WidgetProjector", () => {
  it("applies events in order", async () => {
    const projection = await project(created, deleted);

    expect(await projection.find("tenant-1", "widget-1")).toEqual({
      name: "Meter",
      deleted: true,
      version: 2,
    });
  });

  it("does not bring back a deleted widget when the create is late", async () => {
    const projection = await project(deleted, created);

    expect(await projection.find("tenant-1", "widget-1")).toMatchObject({
      deleted: true,
    });
  });

  it("separates tenants", async () => {
    const projection = await project(created);

    expect(await projection.find("tenant-2", "widget-1")).toBeUndefined();
  });
});
