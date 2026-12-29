import { RuntimeNodeInstrumentation } from "@opentelemetry/instrumentation-runtime-node";
import { resourceFromAttributes } from "@opentelemetry/resources";
import { NodeSDK } from "@opentelemetry/sdk-node";
import type { LogIdentity } from "./logger.js";

export type Telemetry = Readonly<{ shutdown: () => Promise<void> }>;

/**
 * Starts tracing and metrics. Call it before the application creates its
 * instruments. The SDK reads the standard OTEL_* variables itself.
 */
export function startTelemetry(
  identity: LogIdentity,
  env: NodeJS.ProcessEnv,
): Telemetry {
  if (env.OTEL_EXPORTER_OTLP_ENDPOINT === undefined) {
    return { shutdown: () => Promise.resolve() };
  }
  const sdk = new NodeSDK({
    serviceName: identity.service,
    resource: resourceFromAttributes({
      "service.version": identity.version,
      "deployment.environment.name": identity.environment,
    }),
    instrumentations: [new RuntimeNodeInstrumentation()],
  });
  sdk.start();
  return { shutdown: () => sdk.shutdown() };
}
