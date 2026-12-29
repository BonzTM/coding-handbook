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
  // Load the application after telemetry, so that its instruments are active.
  const { buildApplication } = await import("./index.js");
  const fail = (error: unknown): void => {
    logger.error(errorFields(error), "fatal process error");
    stop(1);
  };
  const application = buildApplication({
    config,
    logger,
    telemetry,
    onFatal: fail,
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
  process.once("uncaughtException", fail);
  process.once("unhandledRejection", fail);

  await application.start();
  logger.info({ port: config.http.port }, "worker started");
}

run().catch((error: unknown) => {
  // The logger may not exist yet. The message never contains a config value.
  process.stderr.write(
    `startup failed: ${error instanceof Error ? error.message : "unknown error"}\n`,
  );
  process.exit(1);
});
