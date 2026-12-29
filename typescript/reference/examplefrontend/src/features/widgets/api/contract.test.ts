import { expect, it } from "vitest";
import { z } from "zod";
import { mapHttpError } from "../../../lib/api/errors.js";
import { tolerantEnum } from "../../../lib/api/tolerant-enum.js";
import page from "../../../test/platform-fixtures/page.json" with { type: "json" };
import problem from "../../../test/platform-fixtures/problem.json" with { type: "json" };
import { widgetPageSchema, widgetSchema } from "./widget-schemas.js";

const item = {
  name: "Meter",
  description: null,
  updatedAt: "2026-12-29T18:00:00Z",
  version: 1,
};

it("reads the shared page shape and ignores unknown members", () => {
  const extended = {
    ...page,
    totalEstimate: 1,
    items: page.items.map((entry) => ({ ...item, ...entry, color: "red" })),
  };
  const parsed = widgetPageSchema.parse(extended);

  expect(parsed.nextCursor).toBeNull();
  expect(parsed.items).toEqual([{ ...item, ...page.items[0] }]);
});

it("keeps the page when an item has an unknown enum value", () => {
  const status = tolerantEnum(["active", "retired"], "unknown");
  const schema = widgetPageSchema.extend({
    items: z.array(widgetSchema.extend({ status })),
  });
  const items = ["active", "archived"].map((value) => ({
    ...item,
    ...page.items[0],
    status: value,
  }));
  const parsed = schema.parse({ ...page, items });

  expect(parsed.items.map((entry) => entry.status)).toEqual([
    "active",
    "unknown",
  ]);
});

it("reads the shared error shape and ignores unknown members", () => {
  expect(mapHttpError(409, { ...problem, help: "x" })).toMatchObject({
    kind: "http",
    status: 409,
    code: problem.code,
    requestId: problem.requestId,
    message: problem.detail,
  });
});
