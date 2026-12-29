import { spawnSync } from "node:child_process";
import { mkdtemp, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import { expect, it, onTestFinished } from "vitest";

const script = path.resolve("release-version.mjs");

async function run(manifest: object, ...args: readonly string[]) {
  const folder = await mkdtemp(path.join(tmpdir(), "release-"));
  onTestFinished(() => rm(folder, { recursive: true }));
  await writeFile(path.join(folder, "package.json"), JSON.stringify(manifest));
  const { status, stdout } = spawnSync(process.execPath, [script, ...args], {
    cwd: folder,
    encoding: "utf8",
  });
  return { status, version: stdout.trim() };
}

it.each([
  ["v1.2.0", "1.2.0"],
  ["orders/v1.2.0", "1.2.0"],
  ["v1.2.0-dev.1", "1.2.0-dev.1"],
  ["invoices/v1.2.0-preview.4", "1.2.0-preview.4"],
])("reads the version of the tag %s", async (tag, version) => {
  expect(await run({ version }, tag)).toEqual({ status: 0, version });
});

it.each(["v1.2.1", "1.2.0", "v1.2", "orders/1.2.0", ""])(
  "refuses the tag %j for version 1.2.0",
  async (tag) => {
    expect(await run({ version: "1.2.0" }, tag)).toMatchObject({ status: 1 });
  },
);

it("refuses to publish a private package", async () => {
  const manifest = { version: "1.2.0", private: true };

  expect(await run(manifest, "v1.2.0", "--publish")).toMatchObject({
    status: 1,
  });
  expect(await run(manifest, "v1.2.0")).toMatchObject({ status: 0 });
});
