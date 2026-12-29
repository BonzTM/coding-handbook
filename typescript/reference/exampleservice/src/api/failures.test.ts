import type { InjectOptions } from "fastify";
import { describe, expect, it, onTestFinished } from "vitest";
import { shuttingDown } from "../core/errors.js";
import {
  buildTestApp,
  writer,
  type TestAppOptions,
} from "../testutil/http-app.js";
import { InMemoryWidgetRepository } from "../testutil/in-memory-widget-repository.js";
import { LogCapture } from "../testutil/log-capture.js";
import { readFixture, shapeOf } from "../testutil/shape.js";

const json = { ...writer, "content-type": "application/json" };
const keyed = { ...json, "idempotency-key": "key-1" };

async function setUp(options: TestAppOptions = {}) {
  const context = await buildTestApp(options);
  onTestFinished(() => context.app.close());
  return context;
}

class BrokenRepository extends InMemoryWidgetRepository {
  override get(): Promise<never> {
    return Promise.reject(new Error("select * from secrets"));
  }
}

/** Waits until the operation is cancelled, like a slow query. */
class SlowRepository extends InMemoryWidgetRepository {
  readonly started = Promise.withResolvers<undefined>();

  override list(
    ...[, , , { signal }]: Parameters<InMemoryWidgetRepository["list"]>
  ): Promise<never> {
    this.started.resolve(undefined);
    return new Promise((_resolve, reject) => {
      signal.addEventListener("abort", () => {
        reject(signal.reason as Error);
      });
    });
  }
}

type Case = readonly [string, InjectOptions, number, string];

const cases: readonly Case[] = [
  [
    "malformed JSON",
    { method: "POST", url: "/widgets", headers: keyed, payload: '{"name":' },
    400,
    "malformed_request",
  ],
  [
    "an empty body",
    { method: "POST", url: "/widgets", headers: keyed },
    400,
    "malformed_request",
  ],
  [
    "a path that cannot be decoded",
    { method: "GET", url: "/widgets/%zz", headers: writer },
    400,
    "malformed_request",
  ],
  [
    "a missing idempotency key",
    { method: "POST", url: "/widgets", headers: json, payload: '{"name":"a"}' },
    400,
    "idempotency_key_invalid",
  ],
  [
    "a cursor that the service did not issue",
    { method: "GET", url: "/widgets?cursor=bm9wZQ", headers: writer },
    400,
    "invalid_cursor",
  ],
  [
    "a missing token",
    { method: "GET", url: "/widgets" },
    401,
    "unauthenticated",
  ],
  ["an unknown path", { method: "GET", url: "/nope" }, 404, "not_found"],
  [
    "a method that the path does not support",
    { method: "PATCH", url: "/widgets", headers: writer },
    405,
    "method_not_allowed",
  ],
  [
    "a body over the limit",
    {
      method: "POST",
      url: "/widgets",
      headers: keyed,
      payload: JSON.stringify({ name: "x".repeat(1_100_000) }),
    },
    413,
    "payload_too_large",
  ],
  [
    "a content type that is not JSON",
    {
      method: "POST",
      url: "/widgets",
      headers: { ...keyed, "content-type": "text/csv" },
      payload: "a,b",
    },
    415,
    "unsupported_media_type",
  ],
];

describe("failures", () => {
  it.each(cases)(
    "answers %s with the shared error shape",
    async (_name, request, status, code) => {
      const { app } = await setUp();
      const response = await app.inject(request);

      expect(response.statusCode).toBe(status);
      expect(response.headers).toMatchObject({
        "content-type": expect.stringContaining(
          "application/problem+json",
        ) as unknown,
        "x-content-type-options": "nosniff",
        "referrer-policy": "no-referrer",
      });
      expect(shapeOf(response.json())).toEqual(
        shapeOf(await readFixture("problem.json")),
      );
      expect(response.json()).toMatchObject({
        code,
        status,
        requestId: response.headers["x-request-id"],
      });
    },
  );

  it("names the supported methods on 405", async () => {
    const { app } = await setUp();
    const response = await app.inject({ method: "PATCH", url: "/widgets" });

    expect(response.headers.allow?.split(", ").sort()).toEqual([
      "GET",
      "HEAD",
      "POST",
    ]);
  });

  it("translates each validation failure to a shared field code", async () => {
    const { app } = await setUp();
    const response = await app.inject({
      method: "PUT",
      url: "/widgets/0197a1b2-0000-7000-8000-000000000001",
      headers: writer,
      payload: { name: "", expectedVersion: 0, admin: true },
    });
    const { errors, ...problem } = response.json<{
      errors: { field: string; code: string }[];
    }>();
    const fixture = await readFixture("problem-validation.json");

    expect(response.statusCode).toBe(400);
    expect(problem).toMatchObject({ code: "validation_failed" });
    expect(shapeOf({ ...problem, errors: errors.slice(0, 1) })).toEqual(
      shapeOf(fixture),
    );
    expect(errors.map(({ field, code }) => [field, code])).toEqual([
      ["name", "too_short"],
      ["description", "required"],
      ["expectedVersion", "out_of_range"],
      ["admin", "unknown_field"],
    ]);
  });

  it("hides an unexpected error and logs it once", async () => {
    const logs = new LogCapture();
    const { app } = await setUp({ repository: new BrokenRepository(), logs });
    const response = await app.inject({
      method: "GET",
      url: "/widgets/0197a1b2-0000-7000-8000-000000000001",
      headers: writer,
    });
    const errors = logs.records().filter(({ level }) => level === "error");

    expect(response.json()).toMatchObject({
      status: 500,
      code: "internal_error",
    });
    expect(response.body).not.toContain("secrets");
    expect(errors).toMatchObject([
      { error_type: "Error", error_message: "Error" },
    ]);
    expect(errors[0]?.error_stack).toContain("BrokenRepository.get");
    expect(JSON.stringify(logs.records())).not.toContain("secrets");
  });

  it("ends a request at the deadline with 504", async () => {
    const { app } = await setUp({
      repository: new SlowRepository(),
      requestTimeoutMs: 20,
    });
    const response = await app.inject({
      method: "GET",
      url: "/widgets",
      headers: writer,
    });

    expect(response.json()).toMatchObject({
      status: 504,
      code: "deadline_exceeded",
    });
  });

  it("answers 503 when shutdown cancels a running request", async () => {
    const repository = new SlowRepository();
    const { app, cancelRequests } = await setUp({ repository });
    const pending = app
      .inject({ method: "GET", url: "/widgets", headers: writer })
      .then((response) => response);
    await repository.started.promise;
    cancelRequests(shuttingDown());

    expect((await pending).json()).toMatchObject({
      status: 503,
      code: "shutting_down",
    });
  });

  it("limits each caller and says when to retry", async () => {
    const { app } = await setUp({ rateLimitPerMinute: 1 });
    const list = () =>
      app.inject({ method: "GET", url: "/widgets", headers: writer });
    await list();
    const limited = await list();

    expect(limited.json()).toMatchObject({ status: 429, code: "rate_limited" });
    expect(Number(limited.headers["retry-after"])).toBeGreaterThan(0);
  });
});

describe("overload", () => {
  it("refuses a request above the limit, but never a probe", async () => {
    const repository = new SlowRepository();
    const logs = new LogCapture();
    const { app, cancelRequests } = await setUp({
      repository,
      logs,
      concurrency: 1,
    });
    const list = { method: "GET", url: "/widgets", headers: writer } as const;
    const accepted = app.inject(list);
    await repository.started.promise;
    const refused = await app.inject({ method: "GET", url: "/widgets" });

    expect(refused.statusCode).toBe(503);
    expect(refused.headers["retry-after"]).toBe("1");
    expect(refused.json()).toMatchObject({ code: "overloaded" });
    expect(logs.records()).toMatchObject([
      { message: "request completed", http_status: 503 },
    ]);
    expect((await app.inject("/livez")).statusCode).toBe(200);
    cancelRequests(shuttingDown());
    await accepted;
    const next = await app.inject({ method: "GET", url: "/nope" });
    expect(next.statusCode).toBe(404);
  });
});
