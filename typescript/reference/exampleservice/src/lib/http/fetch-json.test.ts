import { createServer, type Server, type ServerResponse } from "node:http";
import type { AddressInfo } from "node:net";
import { text } from "node:stream/consumers";
import { afterEach, beforeEach, expect, it } from "vitest";
import { fetchJson } from "./fetch-json.js";

const json = (response: ServerResponse) =>
  response.setHeader("content-type", "application/json");

let server: Server;
let origin: URL;

beforeEach(async () => {
  server = createServer((request, response) => {
    switch (request.url ?? "") {
      case "/ok":
        json(response).end('{"ok":true}');
        break;
      case "/versioned":
        response.setHeader(
          "content-type",
          "application/problem+json; charset=utf-8",
        );
        response.end('{"ok":true}');
        break;
      case "/page":
        response.setHeader("content-type", "text/html");
        response.end("<p>Sign in</p>");
        break;
      case "/echo":
        void text(request).then((body) => {
          const { method, headers } = request;
          const { authorization } = headers;
          json(response).end(JSON.stringify({ method, authorization, body }));
        });
        break;
      case "/large":
        // Finite on purpose: a missing limit must fail the test, not the host.
        json(response).end(`"${"x".repeat(4_096)}"`);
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

it("accepts a type that ends with +json", async () => {
  await expect(read("/versioned")).resolves.toEqual({ ok: true });
});

it("refuses an answer that is not JSON", async () => {
  await expect(read("/page")).rejects.toThrow("did not return JSON");
});

it("sends the method, the headers and the body", async () => {
  const answer = fetchJson(new URL("/echo", origin), {
    signal: new AbortController().signal,
    timeoutMs: 200,
    maxBytes: 1_024,
    method: "POST",
    headers: { authorization: "Bearer token" },
    body: "{}",
  });

  await expect(answer).resolves.toEqual({
    method: "POST",
    authorization: "Bearer token",
    body: "{}",
  });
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
