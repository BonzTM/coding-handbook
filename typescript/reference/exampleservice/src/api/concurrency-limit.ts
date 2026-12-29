import type { onRequestHookHandler } from "fastify";
import { overloaded } from "../core/errors.js";
import { isProbe } from "./health-routes.js";

/**
 * Refuses a request while too many are in progress. An early refusal keeps the
 * accepted requests inside their deadline. Probes always pass.
 */
export function limitConcurrency(limit: number): onRequestHookHandler {
  let active = 0;
  return (request, reply, done) => {
    if (isProbe(request.routeOptions.url)) {
      done();
      return;
    }
    if (active >= limit) {
      done(overloaded());
      return;
    }
    active += 1;
    reply.raw.once("close", () => {
      active -= 1;
    });
    done();
  };
}
