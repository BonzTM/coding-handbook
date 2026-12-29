import { expect, it } from "vitest";
import { mapHttpError } from "../../../lib/api/errors.js";
import page from "../../../test/platform-fixtures/page.json" with { type: "json" };
import problem from "../../../test/platform-fixtures/problem.json" with { type: "json" };
import { widgetPageSchema } from "./widget-schemas.js";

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

it("reads the shared error shape and ignores unknown members", () => {
  expect(mapHttpError(409, { ...problem, help: "x" })).toMatchObject({
    kind: "http",
    status: 409,
    code: problem.code,
    requestId: problem.requestId,
    message: problem.detail,
  });
});
