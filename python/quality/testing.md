# Testing

What to test in a Python service, where, and with which tools.

## Default Approach

Use pytest, pytest-asyncio, pytest-cov and the smallest boundary that proves the behavior. [The reference tests](../reference/exampleservice/tests/) show each kind.

### Suites

| Suite | Place | Runs |
|---|---|---|
| unit | `tests/unit/`, which mirrors `src/<app>/` | `make test`, offline, in seconds |
| integration | `tests/integration/`, marked `integration` | `make test-integration`, in Docker |
| container | `docker compose up --build --wait` plus the probes | the CI `container` job |
| load and soak | outside pytest, against a deployed environment | before a capacity or SLO decision |

A narrow run such as `uv run pytest tests/unit/clients` must exit 0 when its tests pass. For this reason only `make test` enforces the coverage floor.

### Choose The Boundary

| What changed | Prove it with |
|---|---|
| a domain rule, a parser, a retry decision | a unit test over fakes |
| a route, middleware, an error | the application in process |
| an outbound client | a transport fake |
| SQL, a transaction, a lock, a migration | PostgreSQL |
| a published shape | exact keys and the shared fixture |
| settings, start, drain | the real server or container |

A few container checks prove the wiring. They do not replace the tests below them.

### Names And Structure

- Name a file `test_<subject>.py` and a test for the behavior that a reader sees: `test_replay_is_byte_identical_and_marked`.
- Do one action in each test. Use plain `assert`.
- Use `parametrize` when setup and assertion are the same for all inputs. Give an unclear case an `id`. Split the test when the setup branches.
- A builder returns a valid value and takes only the fields that the test changes.
- Do not use a base class or `setUp()`. Use fixtures.
- Do not loop over cases in one test. The first failure hides the rest.

### Isolation

- Tests construct `Settings(...)`. They read no `.env` file.
- `filterwarnings = ["error"]` turns a deprecation or an unclosed resource into a failure. Fix the cause.
- Build the application for each test. `build_http_app()` takes fakes. `create_app()` takes the real adapters without I/O.
- Put a fixture in `conftest.py` when most tests below it use it. pytest runs it only for a test that names it, so it costs the others nothing. Keep the rest beside their tests. A fixture has no hidden assertion or network call.
- Do not use `autouse=True` for state. A test names what it depends on. The only use is to undo a process-wide change, as `restore_logging` does.
- Close what a fixture opens after its `yield`.
- Default to function scope. Only expensive infrastructure, such as the PostgreSQL container, has session scope.

### Fakes

- Write a fake for each port in `tests/fakes.py`. It has state and behavior, not recorded calls.
- Extend the fake when the port changes. The integration suite proves the real adapter.
- Use `unittest.mock` only for one injected failure that a fake cannot express, with `autospec=True`. Patch the name where the code looks it up. Do not patch what a constructor can receive.
- Assert an outcome. Assert a call only when the call is the contract, for example an audit event.

### Asynchronous Tests

- Use strict mode. Mark each test `@pytest.mark.asyncio` and each fixture `@pytest_asyncio.fixture`.
- Keep the event loop of each test. Never create a client, an engine or a task on import.
- Coordinate with `asyncio.Event`. Inject the clock, the sleep and the random source.
- Do not sleep to wait for a result. A short real timeout is acceptable only when the timeout is the behavior under test.
- Await or cancel every task that the test starts.
- Do not assert one exact interleaving, unless the order is the contract.

### Finite Input

WARNING: Never write an endless body, generator or loop in a test. When the limit under test breaks, the test fills the memory of the machine.

- Send a fixed amount that is a few times the limit. Assert how much was read.
- Put `asyncio.timeout()` around a loop that should stop.
- `faulthandler_exit_on_timeout` ends a hung run. It is the last resort, not the limit.

### HTTP

- Use `httpx2.AsyncClient` with `ASGITransport`. It does not run the lifespan. `TestClient` runs the application on another event loop, so do not share an asynchronous resource with it. `tests/unit/test_main.py` runs it with `app.router.lifespan_context(app)`.
- Test outbound clients with `httpx2.MockTransport`: success, each status class, a malformed and an oversized body, a timeout, cancellation and exhaustion. Prove that a failure writes no response value or credential to the log. A fake of the port does not prove the parsing of the client. A library such as RESPX needs an ADR. DNS, TLS and pooling need a real local server.
- Test shutdown on a real socket, as `tests/unit/test_server.py` does.

### Contracts

- Copy the shared fixtures that you use into `tests/platform-fixtures/`. `tests/platform_fixtures.py` compares member names and JSON types.
- Assert exact keys for your own shapes. Keep a small expected object in the test, and a large one in a file.
- A provider test proves what you send. A consumer test proves that you accept one added property and handle an unknown enum value.
- Replace only values that change on each run, such as an identifier. Never remove a field from the expected output to make a test pass.
- A changed fixture is a contract change. Review it as one.
- `tests/unit/test_openapi.py` fails when the published document is stale. Regenerate it with `make openapi` and review the diff.

### PostgreSQL

- `testcontainers` starts the image from `docker-compose.yml`, so tests, development and CI use one version.
- Alembic builds the schema. Never use `create_all()`.
- The migration runs as the owner of the schema, and the tests as the application user, [as in production](../operations/deployment.md#migrations). A missing grant then fails in the suite.
- Empty the tables before each test. Never use a shared database.
- The suite fails when Docker is absent. It never skips itself.
- A mocked session or SQLite proves nothing about locks, types or constraints.

### Coverage

The floor is a ratchet, not a goal. Raise it when coverage rises. Never lower it for a merge. Read the missing lines. Decisions, parsing, authorization, error mapping, retries and cancellation need tests for their failure paths. Wiring does not need a contrived test. `make test` measures only the offline suite, so `db/` looks lower than it is.

### Flaky Tests

A flaky test is a failing test. Find the shared state, the real clock or the unordered result. Do not add a rerun plugin, a longer sleep or `xfail`.

1. Repeat the one test with `PYTHONASYNCIODEBUG=1`.
2. Look for a hidden clock, a leaked task, a shared global, a fixed port or an unordered set.
3. If an incident forces you to skip it, name an owner and a date.
4. Write the cause in the fixing commit.

### Prove That A Test Works

For a fix, put the defect back and see the test fail. Do this in a copy, with a memory limit.

### Property-Based Tests

Hypothesis is useful for a parser, a normalization, an ordering rule or a state machine. For a business rule, a short table of cases is enough. It needs an ADR, a limit on examples, and a normal regression test for each failure that it finds.

### Load And Soak

Run load tests against a deployed environment, not in pytest. Record the request mix, the image digest, the limits, latency, errors and memory. They justify pool sizes, concurrency and objectives. A soak test shows a leak.

### Events

Test the shared fixture, a duplicate, a retry, exhaustion, an outage, a storage error while the database works, a failed dead-letter write and a stop during work, with the real broker. See [the shared proofs](../../platform/events.md#verification-and-proof).

### What Not To Test

Framework behavior, a library through mocks of that library, generated code, a dataclass that stores a field, a private helper that a public test already covers, and lines of `main.py` beyond one start.

## Common Mistakes And Forbidden Patterns

- An unmarked asynchronous test.
- A date in the future that will pass.
- A real network call in the unit suite.
- An integration suite that CI does not run.
- A golden file that was regenerated without review.

## Verification And Proof

```bash
make test
make test-integration
PYTHONASYNCIODEBUG=1 uv run pytest
```

Each behavior change has a test that fails without it.

Related: [time](../foundations/time.md), [concurrency and asyncio](../foundations/concurrency-and-asyncio.md).
