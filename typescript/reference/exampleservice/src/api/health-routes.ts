import type { FastifyPluginCallback } from "fastify";
import type { Readiness } from "../lib/lifecycle/readiness.js";

export type HealthRoutesOptions = Readonly<{ readiness: Readiness }>;

const PATHS: ReadonlySet<string | undefined> = new Set(["/livez", "/readyz"]);

export function isProbe(route: string | undefined): boolean {
  return PATHS.has(route);
}

// logLevel "silent" keeps probes out of the access log.
const probe = { logLevel: "silent", schema: { hide: true } } as const;

export const healthRoutes: FastifyPluginCallback<HealthRoutesOptions> = (
  app,
  { readiness },
  done,
) => {
  app.get("/livez", probe, () => ({ status: "ok" }));
  app.get("/readyz", probe, async (_request, reply) => {
    const ready = await readiness.isReady();
    return reply
      .code(ready ? 200 : 503)
      .send({ status: ready ? "ready" : "not_ready" });
  });
  done();
};
