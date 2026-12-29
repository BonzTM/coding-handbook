import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { afterEach, beforeEach, expect, it } from "vitest";
import { fetchJson } from "./fetch-json.js";

let server: Server;
let origin: URL;

beforeEach(async () => {
  server = createServer((request, response) => {
    switch (request.url ?? "") {
      case "/ok":
        response.end('{"ok":true}');
        break;
      case "/large":
        // Finite on purpose: a missing limit must fail the test, not the host.
        response.end(`"${"x".repeat(4_096)}"`);
        break;
      case "/moved":
        response.writeHead(302, { location: "/ok" }).end();
        break;
      default:
        // Never answers. The time limit must end the request.
        break;
    }
  });
  await new Promise<void>((resolve) => {
    server.listen(0, "127.0.0.1", resolve);
  });
  const { port } = server.address() as AddressInfo;
  origin = new URL(`http://127.0.0.1:${String(port)}`);
});

afterEach(() => {
  server.closeAllConnections();
  server.close();
});

const read = (path: string, signal = new AbortController().signal) =>
  fetchJson(new URL(path, origin), { signal, timeoutMs: 200, maxBytes: 1_024 });

it("reads a bounded document", async () => {
  await expect(read("/ok")).resolves.toEqual({ ok: true });
});

it("stops at the size limit", async () => {
  await expect(read("/large")).rejects.toThrow("too large");
});

it("does not follow a redirect", async () => {
  await expect(read("/moved")).rejects.toThrow();
});

it("ends at the time limit", async () => {
  await expect(read("/silent")).rejects.toMatchObject({ name: "TimeoutError" });
});

it("ends when the caller stops", async () => {
  const caller = AbortSignal.abort(new Error("caller stopped"));

  await expect(read("/silent", caller)).rejects.toThrow("caller stopped");
});
