# HTTP Services

How to build a Fastify service that meets the [HTTP contract](../../platform/http-contract.md).

## Default Approach

The platform contract owns the error shape, JSON rules, lists, idempotency, headers, limits and middleware order. This page owns the Fastify implementation. [exampleservice](../reference/exampleservice/) is the worked example for every rule here.

### Application Shape

- Build the application in a function that receives its dependencies. Tests call it with fakes and `app.inject()`.
- Register routes in plugins. Await each `register`, so that hooks exist before the routes that need them.
- A handler maps input, calls one use case, and maps the result. It holds no business rule and no SQL. The same applies to a hook and a decorator.
- Core never receives a Fastify request or a raw body.
- Set `keepAliveTimeout` to the [platform value](../../platform/operations.md#deadlines). The defaults of Fastify and Node.js are shorter than the idle timeout of some proxies, and the client then gets a 502.
- Fastify is the default. Use Express only for inherited middleware or a platform limit, and record the reason. Never run both in one new service.
- Declare Zod schemas for the path, query, body, headers and every response. `z.strictObject` rejects an unknown request property. Use `z.object` for responses. Give each string in the path, query and headers a maximum length.

```ts
app.get(
  "/widgets/:id",
  {
    schema: {
      operationId: "getWidget",
      params: widgetIdParamsSchema,
      response: { 200: widgetResponseSchema, default: problemResponse },
    },
  },
  async (request) =>
    encodeWidget(
      await options.widgets.get(
        request.principal,
        parseWidgetId(request.params.id),
        { signal: request.cancellation },
      ),
    ),
);
```

### Errors

- Use one function that turns any error into a problem document. Use it in `setErrorHandler`, `setNotFoundHandler` and `frameworkErrors`.
- Fastify marks a request that it cannot read with a 4xx `statusCode`. Map every such error to a client error. An unmapped one becomes a false 500.
- Fastify answers a wrong method with 404. Register the other methods for each path and answer 405 with `Allow`.
- Fastify runs no hooks for a URL that it cannot decode. Set the response headers and write the access record in `frameworkErrors`.
- Translate Zod issue names to the shared field codes. See [field-errors.ts](../reference/exampleservice/src/api/field-errors.ts).

### Cancellation And Deadline

WARNING: Do not use Fastify's `request.signal` or `handlerTimeout`. For a request with a body, the signal aborts as soon as the body is read, and the timeout never fires. See [fastify#7348](https://github.com/fastify/fastify/issues/7348).

Build the signal from the **response**: abort when it closes before it is finished, and when the deadline passes. Copy [request-signal.ts](../reference/exampleservice/src/api/request-signal.ts). Pass the signal to every use case.

Check the signal before a commit, never after it. A write that committed is a success, and the caller must learn that.

### Authentication

- Verify access tokens with `jose` as [security.md](../operations/security.md#access-tokens) describes. Do it in an `onRequest` hook, before Fastify reads the body.
- Attach a typed principal. Never pass a raw token or raw claims inward.
- Register the rate limit after authentication, so that it counts each caller.
- Authorize the action and the resource in the use case, before the change.
- A cookie session needs CSRF protection. CORS is an allowlist for browsers, not authentication.
- Set `trustProxy` from `HTTP_TRUSTED_PROXIES`. See [audit](../operations/security.md#audit).

### Idempotent Create

Follow [add-idempotent-write](../recipes/add-idempotent-write.md). The claim, the write and the stored response share one transaction.

### Work After The Response

Work that continues after the response belongs in a durable queue. For an upload or a stream, bound the bytes, check the content instead of the file name, respect backpressure and pass the signal.

### OpenAPI

`@fastify/swagger` builds the document from the route schemas. Commit it as `api/openapi.yaml`. A test compares the file with the routes, so an API change always shows in the diff. The `contract` job of [the CI workflow](../templates/github-workflows-ci.yml) compares it with the base branch and fails on a breaking change.

## Common Mistakes And Forbidden Patterns

- A second error format for 404, 405 or framework errors.
- A signal check after `COMMIT`.
- A probe that needs a token or appears in the access log.
- A tenant that comes from the path, query or body.

## Verification And Proof

- Compare real responses with the [platform fixtures](../../platform/fixtures/README.md).
- Test each failure class: malformed JSON, unknown path, wrong method, oversized body, wrong content type, missing token, denied role, conflict, deadline and unexpected error. No log and no body contains the rejected value.
- Test the largest page and a page size above the maximum.
- Send the same key twice at the same time. Confirm one effect. See [add-idempotent-write](../recipes/add-idempotent-write.md).
- Start the built artifact as a process. Drop a client during a write, and confirm the rollback. A test with `inject()` cannot show this.
- Confirm that `api/openapi.yaml` matches the routes.

Related: [errors and logging](../foundations/errors-and-logging.md), [database](database.md), and [resilience](../operations/resilience.md).
