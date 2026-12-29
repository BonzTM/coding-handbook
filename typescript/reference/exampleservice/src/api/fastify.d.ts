import type { Principal } from "../core/auth.js";

declare module "fastify" {
  interface FastifyRequest {
    principal: Principal | undefined;
    /** Aborts on client disconnect and at the request deadline. */
    cancellation: AbortSignal;
  }
}
