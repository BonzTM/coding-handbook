import type { FastifyInstance, HTTPMethods } from "fastify";
import { AppError, notFound } from "../core/errors.js";

/** Answers wrong paths with 404 and wrong methods on a known path with 405. */
export function trackMethods(app: FastifyInstance): () => void {
  const methods = new Map<string, Set<string>>();
  app.addHook("onRoute", (route) => {
    const known = methods.get(route.url) ?? new Set<string>();
    for (const method of [route.method].flat()) known.add(method);
    methods.set(route.url, known);
  });
  app.setNotFoundHandler(() => {
    throw notFound();
  });
  return () => {
    for (const [url, allowed] of [...methods]) {
      registerWrongMethods(app, url, [...allowed]);
    }
  };
}

function registerWrongMethods(
  app: FastifyInstance,
  url: string,
  allowed: readonly string[],
): void {
  const method = app.supportedMethods.filter(
    (candidate): candidate is HTTPMethods => !allowed.includes(candidate),
  );
  app.route({
    method,
    url,
    schema: { hide: true },
    handler: (_request, reply) => {
      void reply.header("allow", allowed.join(", "));
      throw new AppError(
        "method_not_allowed",
        "The resource does not support this method.",
      );
    },
  });
}
