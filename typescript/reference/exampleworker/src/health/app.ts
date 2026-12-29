import Fastify, { type FastifyInstance } from "fastify";
import type { Readiness } from "../lib/lifecycle/readiness.js";

/** Longer than the idle timeout of common proxies. The default is 72 s. */
const KEEP_ALIVE_TIMEOUT_MS = 120_000;

/** Serves the probes. A worker has no other HTTP route. */
export function buildHealthApp(readiness: Readiness): FastifyInstance {
  const app = Fastify({
    logger: false,
    bodyLimit: 1_024,
    keepAliveTimeout: KEEP_ALIVE_TIMEOUT_MS,
  });
  app.get("/livez", () => ({ status: "ok" }));
  app.get("/readyz", async (_request, reply) => {
    const ready = await readiness.isReady();
    return reply
      .code(ready ? 200 : 503)
      .send({ status: ready ? "ready" : "not_ready" });
  });
  return app;
}
