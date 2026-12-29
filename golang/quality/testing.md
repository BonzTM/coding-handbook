# Testing

How to prove that a change works, and how to keep the tests fast and honest.

## Default Approach

Use the standard `testing` package. Test behavior through the smallest stable interface: a use case, the complete handler chain or the storage package.

| Test | Proves | Where |
|---|---|---|
| unit | rules, parsing, mapping | next to the code, in `make test` |
| transport | the chain from request to response, against the contract | `internal/api/...`, in `make test` |
| integration | SQL, constraints, transactions, migrations | `//go:build integration`, in `make integration` |
| fuzz | parsers of untrusted input | seeds in `make test`, search on demand |
| benchmark | a performance claim | on demand |
| end to end | a few journeys through the built images | the pipeline of the suite |

### Write A Test

1. Write the test. See it fail for the expected reason.
2. Make it pass.
3. Break the new code once, and confirm that the test fails again. A test that cannot fail proves nothing.

- Put cases in a table when they share all steps. Write separate tests when each case needs its own setup.
- Use the external package `foo_test`. It sees what a caller sees.
- Compare errors with `errors.Is` and `errors.AsType`. Do not compare text.
- Compare simple values with `==` and slices with `slices.Equal`. Add `go-cmp` when you compare large values, or `testify/require` when a test has many preconditions that must stop it. Both need the record that [framework-selection.md](../decisions/framework-selection.md) asks for. Use one style in a package.
- Every input is finite. A test for a size limit sends a body a little over the limit. An endless body takes the machine down on the day when the limit breaks.

### Doubles

Write a small fake that implements the interface of the consumer: a map, a list, a function field. Assert on the result, not on the calls. A test that scripts each call fails on a harmless refactor and passes on a real defect. A mock generator needs an ADR.

Use the real thing when it is cheap: `httptest` for HTTP, an in-memory connection for gRPC, an embedded server for NATS. Use a real PostgreSQL for SQL.

### Time And Goroutines

Test time and concurrency in a `testing/synctest` bubble. Time in it moves only when every goroutine waits, so a test of a ten-minute retry schedule ends in a millisecond.

```go
synctest.Test(t, func(t *testing.T) {
	go worker.Run(ctx)
	time.Sleep(10 * time.Minute) // fake time
	synctest.Wait()              // every goroutine is blocked or finished
})
```

- The bubble also finds leaks. The test fails when a goroutine is still blocked at its end.
- **Every package that owns long-lived goroutines proves that they end.** Use a bubble. With a real network or database, cancel the context and wait for the run function to return.
- `httptest.NewTestServer(t, handler)` gives a server and a client on an in-memory network that works in a bubble. Call `server.Client()` before you read `server.URL`. The first call sets it.
- A goroutine that waits for a `sync.Mutex` does not count as blocked. A fake must not hold a mutex while it waits for time.
- A real network, a real database and a file do not work in a bubble. Poll a condition with a time limit there.
- Outside a bubble, never use `time.Sleep` to wait for something.
- Pass a clock function to code that writes times. See [time.md](../foundations/time.md).

### Parallel Tests

Use `t.Parallel()` for a slow test that shares nothing. Go already runs packages in parallel, and a `synctest` test or a test with `t.Setenv` cannot be parallel. Parallel tests find only races in shared package variables, and this handbook forbids those. A race inside the code needs a test that calls the code from several goroutines. `make race` runs all tests with the race detector.

### Integration

- The suite reads `TEST_DATABASE_URL` and fails without it. A skipped test looks like a passed one.
- Each test creates its own schema and applies the migrations as a migration user. The code under test connects as a service user, because with one user a missing grant shows only after the release. `TEST_DATABASE_URL` therefore needs a user that can create roles. See [database_integration_test.go](../reference/exampleservice/internal/db/database_integration_test.go). Tests can then run together and need no cleanup order.
- Prove the behavior that only the database has: a unique constraint, a rollback, two transactions at the same time.

### Fuzzing

```go
func FuzzDecodeCursor(f *testing.F) {
	f.Add("")
	f.Fuzz(func(t *testing.T, raw string) { ... })
}
```

Assert a property, such as "decode after encode returns the same value" or "never panics". Use a fuzz target also for a property of an encoder or a state machine. A property library or a mutation tool needs an ADR. Commit each failing input that the search finds in `testdata/fuzz/`. Search with `go test -fuzz=FuzzDecodeCursor -fuzztime=30s ./internal/core`.

### Golden Files

Use an inline string for a short output. For a long one, use a file:

```go
var update = flag.Bool("update", false, "rewrite the golden files")

func golden(t *testing.T, name string, got []byte) {
	t.Helper()
	path := filepath.Join("testdata", name)
	if *update {
		if err := os.WriteFile(path, got, 0o600); err != nil {
			t.Fatal(err)
		}
	}
	want, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	if !bytes.Equal(got, want) {
		t.Errorf("%s differs; run the test with -update and read the diff\ngot:\n%s", path, got)
	}
}
```

Review a change of a golden file as a change of the contract.

### Coverage

- Cover the core, each error mapping and each decoder of untrusted input.
- **A change does not lower the coverage of these packages.** The reviewer compares `make cover` before and after.
- The gate has no percentage. Tests of trivial code reach a percentage for the whole project, and it hides a refusal that nobody tests.

To join the coverage of several runs, write binary profiles into one directory:

```bash
mkdir -p covdata
go test -cover ./... -args -test.gocoverdir="$PWD/covdata"
go tool covdata percent -i=covdata
```

`GOCOVERDIR` works for a binary from `go build -cover`. `go test` ignores it.

### Benchmarks And Load

- Use `for b.Loop()`. Run with `-benchmem -count=10` and compare with `benchstat`.
- To find the reason for a slow or large result, profile the benchmark:

  ```bash
  go test -bench=BenchmarkEncode -cpuprofile=cpu.out -memprofile=mem.out ./internal/events
  go tool pprof -http=localhost:0 cpu.out
  ```

  For a running service, serve `net/http/pprof` on a second listener on `127.0.0.1` only, and reach it with a port forward. A CPU profile of a representative hour is also the input for `default.pgo`.
- Load-test a deployed instance before you set an objective or change a hot path. Record the request mix, the rate and the result next to the objective.
- Run a soak test for hours to find a slow leak. Watch memory and goroutines. The `goroutineleak` profile of `runtime/pprof` names goroutines that can never continue.

## Common Mistakes And Forbidden Patterns

- A test that repeats the implementation or a mock.
- An assertion on map order or on error text.
- A fixture that expires on a calendar date.
- A shared database that tests must clean.
- A test that passes when its dependency is absent.

## Verification And Proof

`make verify` and `make integration` pass. For a fix, the report names the test that failed before the change.
