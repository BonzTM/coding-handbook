# Testing

Tests that prove behavior in a TypeScript repository.

## Default Approach

Test an observable contract at the narrowest boundary that proves it. Then add a few real integration paths.

### Test Types

| Test type | Use for | Tools |
|---|---|---|
| unit | domain rules, parsers, mappers, retry decisions | Vitest |
| transport | Fastify decoding, authorization, status and problem mapping | `app.inject()` |
| component | accessible React behavior | React Testing Library, user-event |
| integration | PostgreSQL, migrations, the built process | Testcontainers |
| contract | HTTP, event and library compatibility | schemas, fixtures, packed consumers |
| external boundary | browser HTTP; backend HTTP client | MSW; a local HTTP server |
| end-to-end | a few critical journeys | Playwright with `@axe-core/playwright` |

Unit and component tests are fast and offline. Integration tests need their own script and CI job. A mocked database is not an integration test.

### Vitest

Vitest runs TypeScript as native ESM, so tests and production use one module system. See [ADR 0001](../decisions/0001-vitest-test-runner.md).

- Copy [vitest.config.mjs](../templates/vitest.config.mjs) and [vitest.integration.config.mjs](../templates/vitest.integration.config.mjs). React configures Vitest in [vite.config.ts](../reference/examplefrontend/vite.config.ts) with `jsdom`, and imports `@testing-library/jest-dom/vitest` in its setup file.
- Import `describe`, `expect`, `it` and `vi`. Do not enable globals.
- Vitest checks no types. `tsc --noEmit` is a separate gate.
- Vite resolves some imports that Node.js rejects. Start the built artifact in a smoke test.
- When one repository has a backend and a frontend, give each its own configuration.

### Structure

- Name a test by behavior and outcome: `rejects an expired idempotency key`.
- Keep a test beside its module. Put a test that crosses modules in `src/integration`. One command must run one test.
- Prefer focused cases. Use `it.each` only when setup, action and assertion are the same.

### Test Doubles

- Write a small fake for a port that you own. It models behavior, not a list of calls.
- Mock only a boundary that the test does not own. Never mock the subject, a Zod parse, SQL or a React hook. An asserted call order breaks on a refactoring and misses defects.
- Inject dependencies. Keep `vi.mock` rare and local. Restore mocks after each test.

### React

Query the page as a user does, in this order: `getByRole` with a name, `getByLabelText`, `getByPlaceholderText` when it is the real label, `getByText` or `getByDisplayValue`, and a test ID last.

```tsx
it("submits through the accessible control", async () => {
  const user = userEvent.setup();
  const onSave = vi.fn<() => Promise<void>>().mockResolvedValue(undefined);
  render(<SaveButton onSave={onSave} />);

  await user.click(screen.getByRole("button", { name: "Save widget" }));

  expect(onSave).toHaveBeenCalledTimes(1);
});
```

- Await every interaction. Use `findBy*` for an element that will appear, and `waitFor` only for a condition that becomes true later.
- Cover keyboard, name, focus, the link between a field and its error, and the loading, empty, error, success, disabled and retry states.
- Do not assert component internals, hook calls, CSS classes or large DOM snapshots.

### MSW

Copy [server.ts](../reference/examplefrontend/src/test/server.ts) and [setup.ts](../reference/examplefrontend/src/test/setup.ts).

- A handler checks the method, path, headers and body before it answers. An unhandled request fails the test.
- Keep the normal handlers in one place and override them in a test. Reset after each test, and close the server at the end.
- Cover latency with controlled promises, an HTTP error, a malformed success, an abort, a retry and a network failure.
- MSW does not prove that the real service agrees. Add shared fixtures or contract tests.

Test a backend HTTP client against a local HTTP server, so that the URL, headers, timeout, size limit and parse run for real. Never call a public service.

### PostgreSQL

Copy [postgres.ts](../reference/exampleservice/src/testutil/postgres.ts). A mock cannot prove SQL, types, constraints, locks or a migration.

- Pin the image. Apply the migrations with the command and the user of the deployment. Run the code under test as the application user, or a missing privilege appears only in production.
- Start one container for each suite or worker. Give each test clean data.
- Bound the start, the queries and the number of workers. Stop the container and close the pool on every path.
- Cover an empty database, the previous schema, constraints, row parsing, rollback and conflicts. Record `EXPLAIN` output apart from the tests.

### Fastify

- Build the application with a test composition and call `app.inject()`. Use a fake port for core. The integration suite proves the real adapter.
- Assert validation, authentication, authorization, content type, status, headers, the exact problem, the success body, and the log and trace IDs.
- Add one smoke test with the real registration order. It finds hook mistakes.

### Contracts

- Start a boundary test from `unknown`. A typed object proves nothing about the parser. Cover missing, `null`, unexpected, oversized, malformed and boundary values.
- A golden fixture is small, synthetic and reviewed. Only an explicit command regenerates it. A changed fixture is a changed contract.
- For a library, install the packed file in a consumer. Test the imports, the declarations, the ESM behavior and each supported Node.js version.

### Determinism

- Inject the clock. Use fake timers only where the timer is the subject. Await a promise or an event, never a sleep.
- Seed random data and keep a failing seed. Sort when the order is not part of the contract. Set the locale and the time zone.
- Do not change `process.env`. When you must, restore it and run the test alone.
- Test files run at the same time. They share no port, singleton, row, fake timer or global handler. Fewer workers are for a resource limit, not for a test that is not isolated.
- WARNING: Never use an endless input. When a limit breaks, a finite input fails the test, and an endless one takes the machine down.

### Failure Paths

- Each changed boundary has a rejection test.
- Security: missing and invalid credentials, a denied role, injection, SSRF, oversized input, replay and redaction.
- Data: a partial write, a duplicate, a conflict, cancellation, rollback, retention and deletion.
- Async: an early and a late abort, a timeout, exhausted retries, a failed sibling, the highest concurrency, a full queue and a drain. Every server, timer, worker and pool stops. Find an open handle. Do not force the exit.
- Errors: each known code and the unknown error.

### Coverage

Coverage shows gaps. It is not the goal.

- Cover decisions, parsing, authorization, error mapping and failure paths. Branches say more than statements.
- Write no test only for a percentage, for example for generated code, wiring or accessors.
- Keep coverage out of `npm run verify` until the project has a stable threshold. Then stop a regression.
- Do not exclude difficult code. Refactor it, or name the suite that proves it.

### Other Tests

- Property tests suit round trips, normalization, ordering and state machines. Keep each counterexample as a normal test. A new library needs the [dependency review](../decisions/framework-selection.md).
- Fuzz a custom parser of untrusted input, with bounded size, on demand or on a schedule.
- Mutation tests are optional for critical modules.
- Load tests and benchmarks need a controlled environment. They are not merge gates.
- A snapshot suits small, stable output. Prefer an inline one. Review each change. Never snapshot a secret, real data, a time or a random ID.

### CI

`npm run verify` runs the offline suites. A separate required job runs the integration suite and keeps its failure output. Run expensive suites as often as their risk needs. A failed scheduled suite has an owner.

## Common Mistakes And Forbidden Patterns

- A suite with only happy paths at a boundary.
- A test that depends on order or on the network.
- An automatic snapshot update.
- A retry of a flaky test until it passes.

## Verification And Proof

- Both suites pass from a clean checkout, and no handle stays open.
- The built backend or frontend passes a smoke test outside Vitest.
- Each changed boundary has a negative test.
- To check a new test, break the code. The test must fail.

Related: [async and cancellation](../foundations/async-and-cancellation.md), [database](../services/database.md), [CI and release](../operations/ci-and-release.md), [Vitest](https://vitest.dev/guide/), [query priority](https://testing-library.com/docs/queries/about/#priority), [MSW](https://mswjs.io/docs/), and [Testcontainers](https://node.testcontainers.org/).
