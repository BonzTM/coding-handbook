import { RuntimeNodeInstrumentation } from "@opentelemetry/instrumentation-runtime-node";
import { FastifyOtelInstrumentation } from "@fastify/otel";
import type { Exception, Span } from "@opentelemetry/api";
import { HttpInstrumentation } from "@opentelemetry/instrumentation-http";
import { PgInstrumentation } from "@opentelemetry/instrumentation-pg";
import { resourceFromAttributes } from "@opentelemetry/resources";
import { NodeSDK } from "@opentelemetry/sdk-node";
import type { FastifyPluginCallback } from "fastify";
import type { LogIdentity } from "./logger.js";

const PROBE_PATHS: ReadonlySet<string | undefined> = new Set([
  "/livez",
  "/readyz",
]);

export type Telemetry = Readonly<{
  /** Adds the route template to HTTP spans and metrics. */
  fastifyPlugin: FastifyPluginCallback | undefined;
  shutdown: () => Promise<void>;
}>;

const disabled: Telemetry = {
  fastifyPlugin: undefined,
  shutdown: () => Promise.resolve(),
};

/**
 * Starts tracing and metrics. Call it before the first import of Fastify or
 * pg, because the instrumentation patches those modules when they load.
 * The SDK reads the standard OTEL_* variables itself.
 */
export function startTelemetry(
  identity: LogIdentity,
  env: NodeJS.ProcessEnv,
): Telemetry {
  if (env.OTEL_EXPORTER_OTLP_ENDPOINT === undefined) return disabled;
  // Both instrumentations record the query string. It can contain personal data.
  const fastify = new FastifyOtelInstrumentation({
    instrumentHooks: false,
    instrumentHandler: false,
    requestHook: (span, { url }) => {
      dropErrorText(span);
      span.setAttribute("url.path", url.split("?", 1)[0] ?? "");
    },
  });
  const sdk = new NodeSDK({
    serviceName: identity.service,
    resource: resourceFromAttributes({
      "service.version": identity.version,
      "deployment.environment.name": identity.environment,
    }),
    instrumentations: [
      new HttpInstrumentation({
        ignoreIncomingRequestHook: (request) => PROBE_PATHS.has(request.url),
        requestHook: dropErrorText,
        startIncomingSpanHook: () => ({ "url.query": undefined }),
      }),
      // The connect spans have no hook, and a failed one contains driver text.
      new PgInstrumentation({
        ignoreConnectSpans: true,
        requestHook: dropErrorText,
      }),
      new RuntimeNodeInstrumentation(),
      fastify,
    ],
  });
  sdk.start();
  return { fastifyPlugin: fastify.plugin(), shutdown: () => sdk.shutdown() };
}

/**
 * The text of an error can quote data, for example the value that PostgreSQL
 * refused. A failed span keeps the type of the error only. Give this hook to
 * every instrumentation that you add.
 */
function dropErrorText(span: Span): void {
  const setStatus = span.setStatus.bind(span);
  span.setStatus = ({ code }) => setStatus({ code });
  span.recordException = (exception) => {
    span.setAttribute("error.type", errorType(exception));
  };
}

function errorType(exception: Exception): string {
  if (typeof exception === "string") {
    // The pg instrumentation passes "... (code: 22007)".
    return /\(code: (\w+)\)/.exec(exception)?.[1] ?? "_OTHER";
  }
  return String(exception.code ?? exception.name ?? "_OTHER");
}
