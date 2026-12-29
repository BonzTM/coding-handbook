import { expect, it } from "vitest";
import { z } from "zod";
import { tolerantEnum } from "./tolerant-enum.js";

const schema = z.object({
  color: tolerantEnum(["red", "blue"], "other"),
  name: z.string(),
});

it("keeps the event when an enum has a value that this version does not know", () => {
  expect(schema.parse({ color: "red", name: "a" }).color).toBe("red");
  expect(schema.parse({ color: "green", name: "a" })).toEqual({
    color: "other",
    name: "a",
  });
});

it.each([undefined, null, 7])("still rejects %j", (color) => {
  expect(schema.safeParse({ color, name: "a" }).success).toBe(false);
});
