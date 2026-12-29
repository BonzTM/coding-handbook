import { expect, it } from "vitest";
import { HttpResponse, http } from "msw";
import { z } from "zod";
import { problem } from "../../mocks/handlers.js";
import { server } from "../../test/server.js";
import { ApiClient } from "./http-client.js";

const client = new ApiClient(new URL("http://localhost/"));

it("rejects a success response that fails its Zod contract", async () => {
  server.use(http.get("*/malformed", () => HttpResponse.json({ id: 42 })));

  await expect(
    client.requestJson("malformed", z.object({ id: z.uuid() })),
  ).rejects.toMatchObject({ kind: "invalid-response" });
});

it("maps an HTTP problem to its stable code", async () => {
  server.use(
    http.get("*/problem", () => problem(403, "forbidden", "Forbidden")),
  );

  await expect(
    client.requestJson("problem", z.object({ ok: z.boolean() })),
  ).rejects.toMatchObject({
    kind: "http",
    status: 403,
    code: "forbidden",
    requestId: "request-1",
  });
});

it("maps a caller abort separately from network failure", async () => {
  const controller = new AbortController();
  controller.abort();

  await expect(
    client.requestJson("widgets", z.object({}), { signal: controller.signal }),
  ).rejects.toMatchObject({ kind: "aborted" });
});
