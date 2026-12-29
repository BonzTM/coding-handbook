import {
  context,
  trace,
  TraceFlags,
  type Context,
  type ContextManager,
} from "@opentelemetry/api";
import { afterEach, describe, expect, it } from "vitest";
import { z } from "zod";
import { ServiceError } from "../core/service-error.js";
import { buildTestApp, testIdentity, writer } from "../testutil/http-app.js";
import { LogCapture } from "../testutil/log-capture.js";
import { readFixture, shapeOf } from "../testutil/shape.js";
import { LogAuditSink } from "./audit.js";
import { createLogger, errorFields } from "./logger.js";

/** Reports one active span for every caller. */
function activateSpan(): void {
  const active: Context = trace.setSpanContext(context.active(), {
    traceId: "4bf92f3577b34da6a3ce929d0e0e4736",
    spanId: "00f067aa0ba902b7",
    traceFlags: TraceFlags.SAMPLED,
  });
  const manager: ContextManager = {
    active: () => active,
    with: (_context, run, self, ...args) => run.apply(self, args),
    bind: (_context, target) => target,
    enable: () => manager,
    disable: () => manager,
  };
  context.setGlobalContextManager(manager);
}

afterEach(() => {
  context.disable();
});

describe("error records", () => {
  const marked = "marked-value";
  const thrownBy = (work: () => unknown): unknown => {
    try {
      return work();
    } catch (error: unknown) {
      return error;
    }
  };
  const driverError = new Error(`invalid input syntax: "${marked}"`, {
    cause: new Error(marked),
  });
  const cases: readonly [string, unknown, string][] = [
    [
      "a driver error",
      Object.assign(driverError, { code: "22007", detail: marked }),
      "Error 22007",
    ],
    ["a parser error", thrownBy(() => JSON.parse(marked)), "SyntaxError"],
    [
      "a validation error",
      thrownBy(() =>
        z.strictObject({ name: z.enum(["a"]) }).parse({ name: marked }),
      ),
      "ZodError name:invalid_value",
    ],
    [
      "an error whose stack has another text",
      Object.assign(new Error("short"), {
        stack: `Error: ${marked}\n    at logging.test.ts:1:1`,
      }),
      "Error",
    ],
    [
      "its own error",
      new ServiceError("the queue is full"),
      "the queue is full",
    ],
  ];

  it.each(cases)(
    "says what failed in %s, without data",
    (_name, error, text) => {
      const logs = new LogCapture();
      const logger = createLogger(testIdentity, "info", logs);
      logger.error(errorFields(error), "failed");
      // How a library logs an error.
      logger.error(error);
      logger.error({ err: error }, "failed");
      const records = logs.records();

      expect(records[0]).toMatchObject({ error_message: text });
      expect(records[1]).toMatchObject({
        error_message: text,
        message: "error",
      });
      expect(records[2]).toMatchObject({ err: { error_message: text } });
      expect(records[0]?.error_stack).toContain("logging.test.ts");
      expect(JSON.stringify(records)).not.toContain(marked);
    },
  );
});

describe("log records", () => {
  it.each([
    "authorization",
    "cookie",
    "password",
    "token",
    "databaseUrl",
    "connectionString",
  ])("hides %s at every depth that a caller can log by mistake", (key) => {
    const logs = new LogCapture();
    const logger = createLogger(testIdentity, "info", logs);
    const leaf = { [key]: "s3cret", kept: "visible" };
    logger.info(leaf, "top");
    logger.info({ request: leaf }, "nested");
    logger.info({ request: { headers: leaf } }, "deep");
    const text = JSON.stringify(logs.records());

    expect(text).not.toContain("s3cret");
    expect(text.match(/visible/g)).toHaveLength(3);
  });

  it("writes the access record in the shared shape", async () => {
    const logs = new LogCapture();
    const { app } = await buildTestApp({ logs });
    activateSpan();
    await app.inject({ method: "GET", url: "/widgets", headers: writer });
    await app.close();
    const record = logs
      .records()
      .find(({ message }) => message === "request completed");

    expect(shapeOf(record)).toEqual(
      shapeOf(await readFixture("log-record.json")),
    );
    expect(record).toMatchObject({
      level: "info",
      service: "widgets",
      http_method: "GET",
      http_route: "/widgets",
      http_status: 200,
      timestamp: expect.stringMatching(/Z$/) as unknown,
    });
  });

  it("keeps probes and query strings out of the access log", async () => {
    const logs = new LogCapture();
    const { app } = await buildTestApp({ logs });
    await app.inject({ method: "GET", url: "/livez" });
    await app.inject({
      method: "GET",
      url: "/widgets?cursor=private",
      headers: writer,
    });
    await app.close();

    expect(logs.records()).toHaveLength(1);
    expect(JSON.stringify(logs.records())).not.toContain("private");
  });

  it("uses only the four shared level names", () => {
    const logs = new LogCapture();
    const logger = createLogger(testIdentity, "debug", logs);
    logger.fatal("stopped");

    expect(logs.records()).toMatchObject([{ level: "error" }]);
  });

  it("writes audit records whatever the application level is", () => {
    const logs = new LogCapture();
    const application = createLogger(testIdentity, "error", logs);
    const audit = new LogAuditSink(testIdentity, logs);
    application.info("not written");
    audit.emit({
      source: "192.0.2.1",
      actor: "user-1",
      tenant: "tenant-1",
      action: "widget.delete",
      resource: "widget-1",
      result: "success",
      requestId: "request-1",
    });

    expect(logs.records()).toMatchObject([
      {
        stream: "audit",
        level: "info",
        actor: "user-1",
        result: "success",
        request_id: "request-1",
      },
    ]);
  });
});
