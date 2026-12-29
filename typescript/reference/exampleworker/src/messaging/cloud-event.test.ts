import { describe, expect, it } from "vitest";
import { buildEvent, WIDGET_ID } from "../testutil/events.js";
import { readFixture } from "../testutil/shape.js";
import {
  MAX_MESSAGE_BYTES,
  parseCloudEvent,
  toWidgetEvent,
} from "./cloud-event.js";

describe("parseCloudEvent", () => {
  it("accepts the shared fixture, also with unknown members", async () => {
    const fixture = (await readFixture("event.json")) as { data: object };
    const extended = {
      ...fixture,
      futureattribute: "x",
      data: { ...fixture.data, futureProperty: true },
    };

    for (const event of [fixture, extended]) {
      expect(parseCloudEvent(JSON.stringify(event))).toMatchObject(fixture);
    }
  });

  it.each([
    ["no tenant", { tenantid: undefined }],
    ["another specification", { specversion: "0.3" }],
    ["a local time", { time: "2026-08-08T12:00:00" }],
  ])("rejects %s", (_name, overrides) => {
    const body = JSON.stringify(buildEvent(overrides));

    expect(() => parseCloudEvent(body)).toThrow();
  });

  it("rejects a message over the size limit before it parses", () => {
    const body = "x".repeat(MAX_MESSAGE_BYTES + 1);

    expect(() => parseCloudEvent(body)).toThrow("too large");
  });
});

describe("toWidgetEvent", () => {
  it("ignores an added payload property", () => {
    const known = { widgetId: WIDGET_ID, name: "Meter", version: 3 };
    const data = { ...known, color: "red" };
    const event = parseCloudEvent(JSON.stringify(buildEvent({ data })));

    expect(toWidgetEvent(event)).toEqual({
      kind: "created",
      tenantId: "tenant-1",
      ...known,
    });
  });

  it("rejects a type that it does not know", () => {
    const type = "widgets.widget.created.v2";
    const event = parseCloudEvent(JSON.stringify(buildEvent({ type })));

    expect(() => toWidgetEvent(event)).toThrow(
      "the event type is not supported",
    );
  });
});
