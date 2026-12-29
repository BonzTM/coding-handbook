# Testing

Testing strategy for TypeScript repositories that need trustworthy behavior rather than green checkmarks.

## Default Approach

Test observable contracts at the narrowest boundary that proves them, then add a small number of real integration paths.

### Test Taxonomy

| Test type | Use for | Default tools |
|---|---|---|
| unit | pure domain rules, parsers, mappers, retry decisions | Vitest |
| transport | Fastify decoding, auth, status and problem mapping | `app.inject()` |
| component | accessible React behavior and user interactions | React Testing Library, user-event |
| integration | PostgreSQL, migrations, multi-module behavior | Testcontainers |
| contract | HTTP/event/library compatibility and golden payloads | Zod schemas, fixtures, packed consumers |
| external-boundary | browser HTTP behavior and backend client protocol | MSW; local HTTP server |
| end-to-end | a few critical deployed user or operator journeys | project-approved browser/deployment harness |

Keep unit and component tests fast and offline. Put real infrastructure behind an explicit integration script or flag and run it in CI. Do not call a mocked database test “integration.”

### Vitest

Vitest is the runner for every package. It runs TypeScript source as native ESM, so the tests and the production build use one module system. [ADR 0001](../decisions/0001-vitest-test-runner.md) records why it replaced Jest.

- Copy [vitest.config.mjs](../templates/vitest.config.mjs) and [vitest.integration.config.mjs](../templates/vitest.integration.config.mjs). A React application configures Vitest inside `vite.config.ts` with `environment: "jsdom"`.
- Import `describe`, `expect`, `it`, and `vi` from `vitest`. Do not enable globals.
- Vitest performs no type checking. `tsc --noEmit` is a separate mandatory gate.
- Vite resolves some imports that Node rejects. Start the built artifact in a smoke test.
- For React, import `@testing-library/jest-dom/vitest` in the setup file.

### Test Structure And Naming

Name tests by behavior and outcome: `rejects an expired idempotency key`, not `test case 3`. Use arrange/act/assert separation when it improves readability, without ritual comments.

Keep tests beside the module they exercise. Put cross-boundary and infrastructure suites in a named integration directory with a distinct Vitest config and script. One command must select one test or suite for fast diagnosis.

Prefer focused cases over giant parameter tables. Use `test.each` only when setup, action, and assertion are genuinely identical across inputs.

### Test Doubles

Use small hand-written fakes at consumer-owned ports. A fake clock, in-memory implementation, controlled promise, or stub logger should model behavior, not a transcript of internal calls.

Mock only boundaries the test does not own. Do not mock the subject, Zod parsing, SQL semantics, or React hooks merely to make the test easy. Over-specified call order couples tests to refactoring and misses observable defects.

Reset spies and mocks after each test. Keep `vi.mock` rare and localized. Explicit dependency injection is the preferred seam.

### React Testing Library

Test the interface as a user perceives it. Query priority is:

1. `getByRole` with accessible name;
2. `getByLabelText` for form controls;
3. `getByPlaceholderText` only when placeholder is the actual accessible affordance;
4. `getByText` and `getByDisplayValue` for visible content;
5. semantic test IDs only when no accessible query can express the contract.

Use `userEvent.setup()` and await interactions. Prefer `findBy*` for an element that will appear and `waitFor` for an assertion that must eventually become true. Do not wrap every action in `waitFor` or use arbitrary delays.

Cover keyboard navigation, accessible name, focus, validation association, loading, empty, error, success, disabled, and retry states where applicable. Assert behavior rather than component internals, hook calls, snapshots, or CSS class implementation.

```tsx
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { SaveButton } from "./save-button.js";

it("submits through the accessible control", async () => {
  const user = userEvent.setup();
  const onSave = vi.fn<() => Promise<void>>().mockResolvedValue(undefined);
  render(<SaveButton onSave={onSave} />);

  await user.click(screen.getByRole("button", { name: "Save widget" }));

  expect(onSave).toHaveBeenCalledTimes(1);
});
```

### MSW For HTTP Fakes

Use MSW at the network boundary for frontend API tests. Handlers validate method, path, required headers, and request body before returning a response. Unhandled requests fail the test.

Define default happy-path handlers centrally and override narrowly per test. Reset overrides after each test and close the server after the suite. Cover latency through controlled timers or promises, HTTP errors, malformed success payloads, abort, retry, and network failure.

MSW does not prove the real service implements the same contract. Pair it with shared contract fixtures or consumer/provider contract tests where independent deployments make drift material.

Backend external HTTP clients use a local in-process HTTP server by default so URL resolution, headers, timeout, abort, size bounds, and parsing execute for real. Do not call public sandboxes from the deterministic suite.

```ts
import { afterAll, afterEach, beforeAll } from "vitest";
import { http, HttpResponse } from "msw";
import { setupServer } from "msw/node";

const server = setupServer(
  http.get("http://localhost/api/widgets/:id", ({ params }) =>
    HttpResponse.json({ id: params.id, name: "Meter" }),
  ),
);

beforeAll(() => server.listen({ onUnhandledFrame: "error" }));
afterEach(() => server.resetHandlers());
afterAll(() => server.close());
```

### PostgreSQL Integration With Testcontainers

Database adapters and migrations run against a real, version-pinned PostgreSQL container. Mocked `pg` results cannot prove SQL, types, constraints, locks, transaction behavior, or migration compatibility.

Start the container once per suite or test worker according to measured isolation needs. Apply migrations through the same supported migration command used by deployment. Give each test a clean schema, database, or transaction strategy that cannot leak state between tests.

Cap startup and query timeouts. Always stop containers and close pools in `finally` or suite teardown. Integration CI needs bounded worker concurrency so parallel containers do not exhaust the runner.

Test empty-database migration, upgrade from the prior supported schema, constraints, row parsing, transaction rollback, concurrency conflicts, and representative queries. When SQL shape matters for performance, capture `EXPLAIN` evidence separately from ordinary correctness tests.

```ts
import { PostgreSqlContainer, type StartedPostgreSqlContainer } from "@testcontainers/postgresql";
import { Pool } from "pg";
import { runMigrations } from "../db/migrate.js";

let container: StartedPostgreSqlContainer;
let pool: Pool;

beforeAll(async () => {
  container = await new PostgreSqlContainer("postgres:17.6").start();
  pool = new Pool({ connectionString: container.getConnectionUri() });
  await runMigrations(pool);
}, 60_000);

afterAll(async () => {
  await pool.end();
  await container.stop();
});

it("round-trips through PostgreSQL", async () => {
  const result = await pool.query<{ value: string }>("SELECT 'ready' AS value");
  expect(result.rows[0]?.value).toBe("ready");
});
```

### Fastify Transport Tests

Build the application through a test composition function and use Fastify `app.inject()` without a real listening socket. Assert validation rejection, authn/authz, content type, status, headers, exact problem details, success body, and log/trace correlation.

Keep core behavior behind a fake port in transport tests; prove the real database adapter in its integration suite. Add a small composition smoke test with real registration order to catch plugin and hook mistakes.

### Contracts And Serialization

Boundary tests start from `unknown` and exercise Zod parsing. Cover missing, null, unexpected, oversized, malformed, boundary, and forward-compatible values. Do not construct already-typed objects and claim the parser works.

Golden fixtures pin important HTTP and event shapes. Keep them small, synthetic, reviewed, and regenerated only through an explicit command. A fixture update is a contract change.

For libraries, `npm pack` and install the tarball into a consumer fixture. Test documented imports, declarations, ESM runtime behavior, and supported Node versions.

### Determinism

A test dependent on scheduling, wall time, random order, network access, locale, timezone, or shared process state is not proof.

- Inject a fixed clock for decisions and use Vitest fake timers only for timer orchestration.
- Never use real sleeps to “let work happen.” Await the owned promise or controlled event.
- Seed random generators and retain failing seeds.
- Sort unordered values before comparison when order is not contractual.
- Set locale and timezone explicitly for relevant suites.
- Avoid mutation of `process.env`; when unavoidable, restore it and do not run those tests concurrently.
- Use unique database identifiers and deterministic cleanup.

Vitest runs test files concurrently. Tests must not share ports, mutable singletons, database rows, fake timers, or global handlers. Reduce workers only for a measured infrastructure constraint, not to hide isolation bugs.

### Async And Cancellation Proof

Test pre-aborted signals, abort during work, timeout, retry exhaustion, sibling failure, bounded fan-out, queue overflow, and graceful drain. Use controlled promises to hold work at a known point and assert the observed concurrency maximum.

Every long-lived server, consumer, timer, worker, subscription, and pool has teardown proof. Run with open-handle detection during diagnosis; do not normalize leaked handles by forcing process exit.

### Negative Paths

Every changed trust boundary includes rejection tests. Security-sensitive code covers missing and invalid authentication, forbidden authorization, injection payloads, SSRF destinations, oversized input, replay, and redaction as applicable.

Data-sensitive code covers partial write, duplicate delivery, conflict, cancellation, rollback, retention, and deletion. Error mapping covers known typed errors and safe unknown fallback.

### Coverage Stance

Coverage is a map and a ratchet, not the goal. Require coverage of domain decisions, parsing, authorization, error/status mapping, and failure paths. Do not write contrived tests for generated code, composition-only wiring, or trivial accessors to inflate a percentage.

Collect coverage separately from `npm run verify` unless the repository has an established stable threshold. Prevent meaningful regression through diff review or a recorded ratchet. Branch coverage matters more than a high statement number when finite outcomes exist.

Do not exclude difficult code merely to improve the report. Refactor it behind a deterministic seam or document why a boundary is proven by a different suite.

### Property, Fuzz, Mutation, And Performance Tests

Property-based tests are useful for round trips, normalization idempotence, ordering laws, and state machines with large input spaces. Adding a generator library follows dependency review. Preserve discovered counterexamples as focused regression tests.

Fuzz custom parsers and decoders that accept untrusted bytes or strings. Bound input size and run exploration on demand or on a schedule, not in the fast gate.

Mutation testing is optional for critical domain or security modules when it reveals weak assertions. Benchmarks and load tests support explicit performance or capacity claims; they do not run as noisy merge gates without a controlled environment.

### Snapshots

Use snapshots only for stable, reviewable structured output where a diff communicates the contract better than focused assertions. Inline snapshots are preferred for small values. Large React DOM snapshots and automatic snapshot updates are forbidden.

Review every snapshot change. Do not snapshot secret-bearing configuration, real production payloads, timestamps, random IDs, or unstable framework markup.

### CI Placement

`npm run verify` runs deterministic unit and component suites offline. The explicit integration job provisions pinned PostgreSQL, runs Testcontainers-backed suites, and publishes useful failure artifacts.

Critical end-to-end, load, fuzz, and mutation suites run at a frequency matching their cost and risk. A scheduled suite failure is owned work, not informational noise.

## Common Mistakes And Forbidden Patterns

- Tests that pass under a transformer while the production ESM artifact cannot start.
- Mocking `pg` and calling it database integration.
- React tests querying implementation classes or asserting hook internals.
- MSW handlers that accept any request or unhandled requests that fall through.
- Real sleeps, live network calls, shared mutable fixtures, or dependence on test order.
- Happy-path-only tests at parsing, auth, persistence, messaging, or cancellation boundaries.
- Snapshot walls, automatic snapshot approval, or aggregate coverage treated as correctness.
- Containers, servers, pools, timers, or workers left open after a suite.
- Retrying flaky tests until CI turns green.

## Verification And Proof

- Backend `dist` or the Vite production bundle passes a runtime smoke test outside the test transform.
- Unit and component suites pass offline, in random file order where supported, with no leaked handles.
- RTL tests use accessible queries and awaited user-event interactions.
- MSW rejects unhandled requests and covers malformed, error, abort, and retry behavior.
- Testcontainers suites apply real migrations and prove queries against pinned PostgreSQL.
- Negative tests cover every changed trust, authorization, data, and failure boundary.
- Async tests prove timeout, abort, concurrency bounds, and drain without real sleeps.
- Coverage review shows critical decisions and error branches are exercised without vanity exclusions.
- CI runs `npm run verify` plus the explicitly gated integration suite.

Related: [../foundations/async-and-cancellation.md](../foundations/async-and-cancellation.md), [../services/database.md](../services/database.md), and [../operations/ci-and-release.md](../operations/ci-and-release.md). Tool anchors: [Vitest](https://vitest.dev/guide/), [Testing Library query priority](https://testing-library.com/docs/queries/about/#priority), [MSW](https://mswjs.io/docs/), and [Testcontainers for Node.js](https://node.testcontainers.org/).
