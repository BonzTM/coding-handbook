import { randomUUIDv7 } from "node:crypto";
import type { IncomingMessage } from "node:http";
import swagger from "@fastify/swagger";
import Fastify, {
  LogController,
  type FastifyBaseLogger,
  type FastifyInstance,
  type FastifyPluginCallback,
  type FastifyReply,
  type FastifyRequest,
} from "fastify";
import {
  jsonSchemaTransform,
  serializerCompiler,
  validatorCompiler,
} from "fastify-type-provider-zod";
import type { Readiness } from "../lib/lifecycle/readiness.js";
import { createErrorHandler } from "./error-handler.js";
import { healthRoutes } from "./health-routes.js";
import { createRequestSignal } from "./request-signal.js";
import { trackMethods } from "./unmatched.js";
import { widgetRoutes, type WidgetRoutesOptions } from "./widgets-routes.js";

const REQUEST_ID = /^[A-Za-z0-9._-]{1,64}$/;
const BODY_LIMIT_BYTES = 1_048_576;
/** Not a registered status. Many proxies log it for a client that left. */
const CLIENT_CLOSED_REQUEST = 499;

export type HttpAppOptions = WidgetRoutesOptions &
  Readonly<{
    logger: FastifyBaseLogger;
    readiness: Readiness;
    requestTimeoutMs: number;
    trustedProxies: readonly string[];
    telemetryPlugin?: FastifyPluginCallback | undefined;
  }>;

export async function buildHttpApp(
  options: HttpAppOptions,
): Promise<FastifyInstance> {
  const handleError = createErrorHandler(options.audit);
  const app = Fastify({
    loggerInstance: options.logger,
    logController: new LogController({
      disableRequestLogging: true,
      requestIdLogLabel: "request_id",
    }),
    bodyLimit: BODY_LIMIT_BYTES,
    // Decides the client address in audit records.
    trustProxy: [...options.trustedProxies],
    requestIdHeader: false,
    genReqId: requestId,
    // Fastify runs no hooks for a URL that it cannot decode.
    frameworkErrors: (error, request, reply) => {
      setResponseHeaders(request, reply);
      logAccessOnClose(request, reply);
      void handleError(error, request, reply);
    },
  });
  app.setValidatorCompiler(validatorCompiler);
  app.setSerializerCompiler(serializerCompiler);
  app.setErrorHandler(handleError);
  app.decorateRequest("principal", undefined);
  app.decorateRequest("cancellation");
  app.addHook("onRequest", (request, reply, done) => {
    const { requestTimeoutMs } = options;
    request.cancellation = createRequestSignal(reply.raw, requestTimeoutMs);
    logAccessOnClose(request, reply);
    done();
  });
  app.addHook("onSend", (request, reply, _payload, done) => {
    setResponseHeaders(request, reply);
    done();
  });
  if (options.telemetryPlugin !== undefined) {
    await app.register(options.telemetryPlugin);
  }
  await app.register(swagger, {
    openapi: {
      openapi: "3.1.0",
      info: { title: "Widgets", version: "1.0.0" },
    },
    transform: jsonSchemaTransform,
  });
  const registerWrongMethods = trackMethods(app);
  await app.register(healthRoutes, options);
  await app.register(widgetRoutes, options);
  registerWrongMethods();
  return app;
}

function setResponseHeaders(request: FastifyRequest, reply: FastifyReply) {
  void reply.headers({
    "x-request-id": request.id,
    "x-content-type-options": "nosniff",
    "referrer-policy": "no-referrer",
    "cache-control": "no-store",
  });
}

/** Runs for every response, including one that the client did not wait for. */
function logAccessOnClose(request: FastifyRequest, reply: FastifyReply): void {
  reply.raw.once("close", () => {
    const disconnected = !reply.raw.writableFinished;
    request.log.info(
      {
        http_method: request.method,
        http_route: request.routeOptions.url ?? "unmatched",
        http_status: disconnected ? CLIENT_CLOSED_REQUEST : reply.statusCode,
        ...(disconnected ? { code: "client_closed_request" } : {}),
        duration_ms: Math.round(reply.elapsedTime * 10) / 10,
      },
      "request completed",
    );
  });
}

function requestId(request: IncomingMessage): string {
  const value = request.headers["x-request-id"];
  return typeof value === "string" && REQUEST_ID.test(value)
    ? value
    : randomUUIDv7();
}
