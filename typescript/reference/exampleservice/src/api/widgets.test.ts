import { afterEach, describe, expect, it, vi } from "vitest";
import { dependencyUnavailable } from "../core/errors.js";
import { bearer, buildTestApp, writer } from "../testutil/http-app.js";
import { InMemoryWidgetRepository } from "../testutil/in-memory-widget-repository.js";
import { readFixture, shapeOf } from "../testutil/shape.js";

const cleanups: (() => Promise<unknown>)[] = [];

afterEach(async () => {
  await Promise.all(cleanups.splice(0).map((close) => close()));
});

async function setUp() {
  const repository = new InMemoryWidgetRepository();
  const context = await buildTestApp({ repository });
  cleanups.push(() => context.app.close());
  const create = (
    key: string,
    body: Readonly<Record<string, unknown>> = { name: "Meter" },
    headers: Readonly<Record<string, string>> = writer,
  ) =>
    context.app.inject({
      method: "POST",
      url: "/widgets",
      headers: { ...headers, "idempotency-key": key },
      payload: body,
    });
  return { ...context, create, repository };
}

describe("widget API", () => {
  it("creates a widget with a server-side UUIDv7 and camelCase members", async () => {
    const { create, audit } = await setUp();
    const response = await create("key-1");

    expect(response.statusCode).toBe(201);
    expect(response.json()).toEqual({
      id: expect.stringMatching(/^[0-9a-f]{8}-[0-9a-f]{4}-7/) as unknown,
      name: "Meter",
      description: null,
      createdAt: "2026-08-08T12:00:00.000Z",
      updatedAt: "2026-08-08T12:00:00.000Z",
      version: 1,
    });
    expect(audit).toMatchObject([
      { action: "widget.create", actor: "user-1", tenant: "tenant-1" },
    ]);
  });

  it("replays the stored response after the widget changed", async () => {
    const { app, create, audit } = await setUp();
    const first = await create("key-1");
    const { id } = first.json<{ id: string }>();
    await app.inject({
      method: "PUT",
      url: `/widgets/${id}`,
      headers: writer,
      payload: { name: "Renamed", description: null, expectedVersion: 1 },
    });
    const afterUpdate = await create("key-1");
    await app.inject({
      method: "DELETE",
      url: `/widgets/${id}`,
      headers: writer,
    });
    const afterDelete = await create("key-1");

    for (const replay of [afterUpdate, afterDelete]) {
      expect(replay.statusCode).toBe(201);
      expect(replay.body).toBe(first.body);
      expect(replay.headers["idempotency-replayed"]).toBe("true");
    }
    const creates = audit.filter(({ action }) => action === "widget.create");
    expect(creates).toHaveLength(1);
  });

  it("scopes an idempotency key to the caller", async () => {
    const { create } = await setUp();
    const mine = await create("key-1", { name: "Mine" });
    const theirs = await create(
      "key-1",
      { name: "Theirs" },
      bearer("user-2", "tenant-1"),
    );

    expect(theirs.statusCode).toBe(201);
    expect(theirs.body).not.toBe(mine.body);
  });

  it("rejects a reused key with a different body", async () => {
    const { create } = await setUp();
    await create("key-1");
    const response = await create("key-1", { name: "Other" });

    expect(response.statusCode).toBe(422);
    expect(response.json()).toMatchObject({ code: "idempotency_key_reused" });
  });

  it("frees the key after a request that failed", async () => {
    const { create } = await setUp();
    await create("key-1");
    const conflict = await create("key-2");
    const retry = await create("key-2", { name: "Gauge" });

    expect(conflict.json()).toMatchObject({
      status: 409,
      code: "widget_name_taken",
    });
    expect(retry.statusCode).toBe(201);
  });

  it("lists pages in the shared envelope", async () => {
    const { app, create, clock } = await setUp();
    for (const name of ["one", "two", "three"]) {
      await create(name, { name });
      clock.advance(1);
    }
    const page = (query: string) =>
      app.inject({ method: "GET", url: `/widgets?${query}`, headers: writer });
    const first = await page("pageSize=2");
    const { items, nextCursor } = first.json<{
      items: { name: string }[];
      nextCursor: string;
    }>();
    const last = await page(`pageSize=2&cursor=${nextCursor}`);
    const clamped = await page("pageSize=5000");
    const fixture = (await readFixture("page.json")) as object;

    expect(items.map(({ name }) => name)).toEqual(["one", "two"]);
    expect(shapeOf({ ...last.json<object>(), items: [] })).toEqual(
      shapeOf({ ...fixture, items: [] }),
    );
    expect(clamped.json<{ items: unknown[] }>().items).toHaveLength(3);
  });

  it("rejects a stale version", async () => {
    const { app, create } = await setUp();
    const { id } = (await create("key-1")).json<{ id: string }>();
    const response = await app.inject({
      method: "PUT",
      url: `/widgets/${id}`,
      headers: writer,
      payload: { name: "Late", description: null, expectedVersion: 7 },
    });

    expect(response.statusCode).toBe(409);
    expect(shapeOf(response.json())).toEqual(
      shapeOf(await readFixture("problem.json")),
    );
    expect(response.json()).toMatchObject({
      type: "/problems/version-conflict",
      code: "version_conflict",
    });
  });

  it("hides a widget of another tenant", async () => {
    const { app, create } = await setUp();
    const { id } = (await create("key-1")).json<{ id: string }>();
    const response = await app.inject({
      method: "GET",
      url: `/widgets/${id}`,
      headers: bearer("user-9", "tenant-2"),
    });

    expect(response.statusCode).toBe(404);
  });

  it("denies a caller without the role and audits once", async () => {
    const { create, audit } = await setUp();
    const reader = bearer("user-1", "tenant-1", "widgets.reader");
    const response = await create("key-1", { name: "Meter" }, reader);

    expect(response.statusCode).toBe(403);
    expect(audit).toEqual([
      {
        source: "127.0.0.1",
        actor: "user-1",
        tenant: "tenant-1",
        action: "authorize",
        resource: "/widgets",
        result: "denied",
        requestId: response.headers["x-request-id"],
      },
    ]);
  });

  it("replays a record that the current schema would refuse", async () => {
    const { create, repository } = await setUp();
    const body = '{"id":"old","name":"Meter"}';
    vi.spyOn(repository, "create").mockResolvedValueOnce({
      created: undefined,
      response: { status: 201, body },
    });
    const response = await create("key-1");

    expect(response.statusCode).toBe(201);
    expect(response.body).toBe(body);
    expect(response.headers).toMatchObject({
      "content-type": "application/json; charset=utf-8",
      "idempotency-replayed": "true",
    });
  });

  it("never returns more than 100 items", async () => {
    const { app, create } = await setUp();
    for (let index = 0; index <= 100; index += 1) {
      await create(`key-${String(index)}`, { name: `W${String(index)}` });
    }
    const response = await app.inject({
      method: "GET",
      url: "/widgets?pageSize=5000",
      headers: writer,
    });
    const page = response.json<{ items: unknown[]; nextCursor: unknown }>();

    expect(page.items).toHaveLength(100);
    expect(page.nextCursor).toEqual(expect.any(String));
  });

  it("audits a write whose result was lost as unknown", async () => {
    const { app, create, audit, repository } = await setUp();
    const { id } = (await create("key-1")).json<{ id: string }>();
    vi.spyOn(repository, "delete").mockRejectedValueOnce(
      dependencyUnavailable(new Error("connection reset"), true),
    );
    const response = await app.inject({
      method: "DELETE",
      url: `/widgets/${id}`,
      headers: writer,
    });

    expect(response.statusCode).toBe(503);
    expect(audit.at(-1)).toMatchObject({
      action: "widget.delete",
      resource: `/widgets/${id}`,
      result: "unknown",
    });
  });

  it.each([
    ["a trusted proxy", ["10.0.0.0/8"], "10.0.0.5", "198.51.100.7"],
    ["another peer", ["10.0.0.0/8"], "203.0.113.50", "203.0.113.50"],
    ["any peer by default", undefined, "10.0.0.5", "10.0.0.5"],
  ])(
    "takes the client address from %s",
    async (_name, trustedProxies, remoteAddress, source) => {
      const { app, audit } = await buildTestApp(
        trustedProxies === undefined ? {} : { trustedProxies },
      );
      await app.inject({
        method: "GET",
        url: "/widgets",
        remoteAddress,
        headers: { "x-forwarded-for": "192.0.2.66, 198.51.100.7" },
      });
      await app.close();

      expect(audit).toMatchObject([{ source }]);
    },
  );
});
