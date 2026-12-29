import { randomUUIDv7 } from "node:crypto";
import type { FastifyInstance } from "fastify";
import pino, { type DestinationStream } from "pino";
import { buildHttpApp } from "../api/app.js";
import type { Principal } from "../core/auth.js";
import { unauthenticated } from "../core/errors.js";
import type { WidgetRepository } from "../core/widget-repository.js";
import { parseWidgetId } from "../core/widget-id.js";
import { WidgetService } from "../core/widget-service.js";
import type { Authenticator } from "../lib/auth/token-authenticator.js";
import { Readiness } from "../lib/lifecycle/readiness.js";
import type { AuditEvent } from "../telemetry/audit.js";
import { Instruments } from "../telemetry/instruments.js";
import { createLogger } from "../telemetry/logger.js";
import { FakeClock } from "./fake-clock.js";
import { InMemoryWidgetRepository } from "./in-memory-widget-repository.js";

/** Maps `Bearer <subject>@<tenant>:<roles>` to a principal. No cryptography. */
const fakeAuthenticator: Authenticator = {
  isReady: () => true,
  authenticate: (authorization) =>
    Promise.try(() => {
      const [, subject, tenantId, roles] =
        /^Bearer (.+)@(.+):(.*)$/.exec(authorization ?? "") ?? [];
      if (subject === undefined || tenantId === undefined) {
        throw unauthenticated();
      }
      return {
        subject,
        tenantId,
        roles: new Set((roles ?? "").split(",")),
      } satisfies Principal;
    }),
};

export const writer = bearer("user-1", "tenant-1");

export function bearer(
  subject: string,
  tenant: string,
  roles = "widgets.reader,widgets.writer",
): Readonly<{ authorization: string }> {
  return { authorization: `Bearer ${subject}@${tenant}:${roles}` };
}

export type TestApp = Readonly<{
  app: FastifyInstance;
  audit: AuditEvent[];
  clock: FakeClock;
  readiness: Readiness;
  cancelRequests: (reason: Error) => void;
}>;

export type TestAppOptions = Readonly<{
  repository?: WidgetRepository;
  logs?: DestinationStream;
  requestTimeoutMs?: number;
  concurrency?: number;
  trustedProxies?: readonly string[];
  rateLimitPerMinute?: number;
}>;

export async function buildTestApp(
  options: TestAppOptions = {},
): Promise<TestApp> {
  const clock = new FakeClock(new Date("2026-08-08T12:00:00.000Z"));
  const repository = options.repository ?? new InMemoryWidgetRepository();
  const audit: AuditEvent[] = [];
  const requests = new AbortController();
  const readiness = new Readiness({
    clock,
    check: () => repository.ping().then(() => true),
  });
  const app = await buildHttpApp({
    logger:
      options.logs === undefined
        ? pino({ level: "silent" })
        : createLogger(testIdentity, "info", options.logs),
    widgets: new WidgetService({
      repository,
      clock,
      createId: () => parseWidgetId(randomUUIDv7()),
    }),
    authenticator: fakeAuthenticator,
    instruments: new Instruments(),
    audit: { emit: (event) => audit.push(event) },
    readiness,
    cancelSignal: requests.signal,
    requestTimeoutMs: options.requestTimeoutMs ?? 10_000,
    concurrency: options.concurrency ?? 100,
    trustedProxies: options.trustedProxies ?? [],
    rateLimitPerMinute: options.rateLimitPerMinute ?? 1_000,
  });
  return {
    app,
    audit,
    clock,
    readiness,
    cancelRequests: (reason) => {
      requests.abort(reason);
    },
  };
}

export const testIdentity = {
  service: "widgets",
  version: "1.4.0",
  environment: "test",
};
