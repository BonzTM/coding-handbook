import { readFile } from "node:fs/promises";

const FIXTURES = new URL("./platform-fixtures/", import.meta.url);

export async function readFixture(name: string): Promise<unknown> {
  return JSON.parse(await readFile(new URL(name, FIXTURES), "utf8")) as unknown;
}

/** Replaces each value with its JSON type, so that only the shape remains. */
export function shapeOf(value: unknown): unknown {
  if (value === null) return "null";
  if (Array.isArray(value)) return value.map(shapeOf);
  if (typeof value !== "object") return typeof value;
  const entries = Object.entries(value).sort(([a], [b]) => (a < b ? -1 : 1));
  return Object.fromEntries(
    entries.map(([name, member]) => [name, shapeOf(member)]),
  );
}
