# Maintainer Reference

Architecture, lifecycle and troubleshooting. The rules are in [AGENTS.md](AGENTS.md) and the topic pages. This page gives the reasons that connect them.

## Architecture

```text
src/api/  ->  src/core/  <-  src/db/
                 ^
        src/lib/ and src/telemetry/
```

- **One package, one deployable.** A workspace, a shared package or a second deployable adds its own releases and compatibility. The product must need it first.
- **Types and schemas do different work.** The compiler makes uncertainty visible. It checks no runtime value. Zod establishes trust at the boundary, and the code inside works with typed values.
- **Core knows nobody.** It owns the words, the decisions and the ports. Every other module translates. Only composition knows all concrete parts, so a test can replace any of them.
- **React follows the same rule.** A route translates navigation, a component translates intent, a feature owns behavior, `src/lib/` owns the network, and TanStack Query owns remote state.

[AGENTS.md](AGENTS.md#module-owners) lists the owner of each backend path. In React, `src/app/` composes, `src/features/` owns behavior and `src/routes/` owns navigation. None of them authorizes.

## Process Lifecycle

Startup has one direction:

1. Parse the configuration. Exit when it is unsafe.
2. Create the logger and start telemetry.
3. Load the application module, so that telemetry can patch its dependencies.
4. Create pools, clients and adapters, then the use cases, then the routes or handlers.
5. Listen, then turn readiness on. Readiness also needs the database and the first signing keys.

Shutdown follows [async and cancellation](foundations/async-and-cancellation.md#graceful-shutdown-and-drain). Migrations run in their own job before the rollout.

A service loop runs until it is cancelled or fails. Never stop it after a number of deliveries.

## Which Proof A Change Needs

Run the narrowest test first. Then add the proof of the boundary:

| Change | Proof |
|---|---|
| contract | fixtures of both versions |
| SQL, transaction or schema | PostgreSQL |
| UI | behavior through roles and the keyboard |
| library | the packed file in a consumer |
| start, stop or import path | the built process or the container |

[testing.md](quality/testing.md) describes each test type. The three reference packages prove the rules. Each has its own lockfile and gate.

## Troubleshooting

| Symptom | Likely cause | First fix |
|---|---|---|
| `ERR_MODULE_NOT_FOUND` only from `dist/` | an import without `.js`, or an alias that exists only in the source | write the import with `.js`; start the built file |
| tests pass, the built application fails | Vite resolved an import that Node.js rejects | run `node dist/main.js`; correct the path or `exports` |
| an import disappears at run time | `verbatimModuleSyntax` removed a type-only import | split `import type` from the runtime import |
| POST handlers are cancelled at random | the code uses Fastify's `request.signal` | use the signal in [HTTP services](services/http-services.md#cancellation-and-deadline) |
| the service exits when the database restarts | the pool or a checked-out client has no `error` listener | see [database](services/database.md#connections) |
| the client gets a 502 now and then | the server closes idle connections before the proxy does | set `keepAliveTimeout`; see [HTTP services](services/http-services.md#application-shape) |
| metrics have no `http.route` | `@fastify/otel` was registered after the routes, or not awaited | register it first and await it |
| spans are missing | the application was imported before the SDK started | load it with a dynamic import |
| a CommonJS package has no named export | the real export differs from the declaration | read its documentation; import the default in one adapter |
| ESLint says a file is outside the project service | no `tsconfig.json` includes it | include it, or add an override without typed rules |
| tests hang at the end | a server, pool, container, timer or worker is open | find the owner; close it in the teardown |
| the configuration works locally, not in the deployment | the example, the manifest and the schema use different names | compare the names; the start must fail |
| a duplicate message creates a second record | the acknowledgement or the inbox row is outside the transaction | see the [event contract](../platform/events.md#consume) |
| an effect runs twice in development | Strict Mode shows a missing cleanup | return a cleanup; move irreversible work to an event |
| the metric store grows without limit | an attribute has an ID, URL, SQL or error text | use a route template and a fixed result |
