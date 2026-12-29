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
- Compare simple values with `==` and slices with `slices.Equal`. Add `go-cmp` when you compare large values. Do not add an assertion library.
- Every input is finite. A test for a size limit sends a body a little over the limit. An endless body takes the machine down on the day when the limit breaks.

### Doubles

Write a small fake that implements the interface of the consumer: a map, a list, a function field. Assert on the result, not on the calls. A mock generator needs an ADR.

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
- `httptest.NewTestServer(t, handler)` gives a server and a client on an in-memory network that works in a bubble. Call `server.Client()` before you read `server.URL`. The first call sets it.
- A goroutine that waits for a `sync.Mutex` does not count as blocked. A fake must not hold a mutex while it waits for time.
- A real network, a real database and a file do not work in a bubble. Poll a condition with a time limit there.
- Outside a bubble, never use `time.Sleep` to wait for something.
- Pass a clock function to code that writes times. See [time.md](../foundations/time.md).

### Parallel Tests

Use `t.Parallel()` for a slow test that shares nothing. Do not use it with `t.Setenv` or a shared fixture. `make race` runs all tests with the race detector.

### Integration

- The suite reads `TEST_DATABASE_URL` and fails without it. A skipped test looks like a passed one.
- Each test creates its own schema and applies the migrations. Tests can then run together and need no cleanup order.
- Prove the behavior that only the database has: a unique constraint, a rollback, two transactions at the same time.

### Fuzzing

```go
func FuzzDecodeCursor(f *testing.F) {
	f.Add("")
	f.Fuzz(func(t *testing.T, raw string) { ... })
}
```

Assert a property, such as "decode after encode returns the same value" or "never panics". Commit each failing input that the search finds in `testdata/fuzz/`. Search with `go test -fuzz=FuzzDecodeCursor -fuzztime=30s ./internal/core`.

### Golden Files

Use an inline string for a short output. For a long one, use a file in `testdata/` and an `-update` flag. Review a change of a golden file as a change of the contract.

### Coverage

`make cover` prints the total. It is not part of the gate and has no target. Read the report for paths that nobody tests: errors, refusals, parsers.

To join the coverage of several runs, write binary profiles into one directory:

```bash
mkdir -p covdata
go test -cover ./... -args -test.gocoverdir="$PWD/covdata"
go tool covdata percent -i=covdata
```

`GOCOVERDIR` works for a binary from `go build -cover`. `go test` ignores it.

### Benchmarks And Load

- Use `for b.Loop()`. Run with `-benchmem -count=10` and compare with `benchstat`.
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
