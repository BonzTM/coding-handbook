// @vitest-environment node
import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { createServer as createVite, type ViteDevServer } from "vite";
import { http, passthrough } from "msw";
import { afterAll, beforeAll, beforeEach, expect, it, vi } from "vitest";
import { server as mockServer } from "./server.js";

let api: Server;
let vite: ViteDevServer;
let origin: string;

beforeAll(async () => {
  api = createServer((request, response) => {
    const { authorization } = request.headers;
    response.end(JSON.stringify({ path: request.url, authorization }));
  });
  await new Promise<void>((resolve) => {
    api.listen(0, "127.0.0.1", resolve);
  });
  const { port } = api.address() as AddressInfo;
  vi.stubEnv("API_TARGET", `http://127.0.0.1:${String(port)}`);
  vi.stubEnv("DEV_ACCESS_TOKEN", "token-1");
  vite = await createVite({
    logLevel: "error",
    server: { host: "127.0.0.1", port: 0, strictPort: false },
  });
  await vite.listen();
  origin = vite.resolvedUrls?.local[0] ?? "";
});

// These requests must reach the real servers.
beforeEach(() => {
  mockServer.use(http.all(/^http:\/\/127\.0\.0\.1:/, () => passthrough()));
});

afterAll(async () => {
  await vite.close();
  api.close();
  vi.unstubAllEnvs();
});

it("answers a page address with the application, not the API", async () => {
  const response = await fetch(
    `${origin}widgets/0197a1b2-0000-7000-8000-000000000001`,
    { headers: { accept: "text/html" } },
  );

  expect(response.headers.get("content-type")).toContain("text/html");
  expect(await response.text()).toContain('<div id="root">');
});

it("forwards /api without the prefix and adds the token on the server", async () => {
  const response = await fetch(`${origin}api/widgets?cursor=a`);

  expect(await response.json()).toEqual({
    path: "/widgets?cursor=a",
    authorization: "Bearer token-1",
  });
});
