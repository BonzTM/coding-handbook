import { loadConfig } from "./config/index.js";
import { createLogger, errorFields } from "./telemetry/logger.js";
import { startTelemetry } from "./telemetry/sdk.js";

async function run(): Promise<void> {
  const config = loadConfig(process.env);
  const identity = {
    service: config.serviceName,
    version: config.version,
    environment: config.environment,
  };
  const logger = createLogger(identity, config.logLevel);
  const telemetry = startTelemetry(identity, process.env);
  // Load the application after telemetry, so that Fastify and pg are patched.
  const { buildApplication } = await import("./index.js");
  const application = await buildApplication({
    config,
    identity,
    logger,
    telemetry,
  });

  const stop = (exitCode: number): void => {
    application.stop({ immediate: exitCode !== 0 }).then(
      () => process.exit(exitCode),
      (error: unknown) => {
        logger.error(errorFields(error), "shutdown failed");
        process.exit(1);
      },
    );
  };
  for (const signal of ["SIGTERM", "SIGINT"] as const) {
    process.once(signal, () => {
      logger.info({ signal }, "shutdown started");
      stop(0);
    });
  }
  for (const event of ["uncaughtException", "unhandledRejection"] as const) {
    process.once(event, (error: unknown) => {
      logger.error(errorFields(error), "fatal process error");
      stop(1);
    });
  }

  await application.start();
  logger.info({ port: config.http.port }, "service started");
}

run().catch((error: unknown) => {
  // The logger may not exist yet. The message never contains a config value.
  process.stderr.write(
    `startup failed: ${error instanceof Error ? error.message : "unknown error"}\n`,
  );
  process.exit(1);
});
