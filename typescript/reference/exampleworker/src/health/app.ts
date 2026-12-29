import Fastify, { type FastifyInstance } from "fastify";
import type { Readiness } from "../lib/lifecycle/readiness.js";

/** Serves the probes. A worker has no other HTTP route. */
export function buildHealthApp(readiness: Readiness): FastifyInstance {
  const app = Fastify({ logger: false, bodyLimit: 1_024 });
  app.get("/livez", () => ({ status: "ok" }));
  app.get("/readyz", async (_request, reply) => {
    const ready = await readiness.isReady();
    return reply
      .code(ready ? 200 : 503)
      .send({ status: ready ? "ready" : "not_ready" });
  });
  return app;
}
