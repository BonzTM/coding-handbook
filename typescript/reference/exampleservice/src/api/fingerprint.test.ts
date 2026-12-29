import Fastify from "fastify";
import { expect, it, onTestFinished } from "vitest";
import { fingerprint } from "./fingerprint.js";

async function hashOf(url: string, payload: object): Promise<string> {
  const app = Fastify();
  onTestFinished(() => app.close());
  app.post("/orders/:id/copies", (request) => ({ hash: fingerprint(request) }));
  const response = await app.inject({ method: "POST", url, payload });
  return response.json<{ hash: string }>().hash;
}

it("is the same for a retry", async () => {
  const send = () => hashOf("/orders/1/copies?draft=true", { note: "a" });

  expect(await send()).toBe(await send());
});

it.each([
  ["path", "/orders/2/copies?draft=true", { note: "a" }],
  ["query", "/orders/1/copies?draft=false", { note: "a" }],
  ["body", "/orders/1/copies?draft=true", { note: "b" }],
])("changes with the %s", async (_part, url, body) => {
  const first = await hashOf("/orders/1/copies?draft=true", { note: "a" });

  expect(await hashOf(url, body)).not.toBe(first);
});
