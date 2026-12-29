# Time

How code reads, stores, compares and tests time.

## Default Approach

- Core code does not call `time.Now`, `time.Since` or `time.Until`. All three read the clock. It takes one: `now func() time.Time`. `main` passes `time.Now`.
- Store and send UTC. Convert to a zone only to show a value to a person, with an explicit `*time.Location`.
- Round to microseconds before you store a value in PostgreSQL. It keeps no more, so the value that you return would differ from the value that you read later.
- Use `time.Duration` for a span. A setting has a unit in its value: `15s`.
- Set a deadline with `context.WithTimeout`, and `defer cancel()`.

### Compare

A value from `time.Now()` has a wall clock and a monotonic clock. A value from JSON or a database has only the wall clock. `==` compares both clocks and the zone.

- Compare with `Equal`, `Before`, `After` or `Compare`. Never use `==` or a map key.
- Measure with `time.Since(start)`. It uses the monotonic clock, so a clock correction does not matter.

### Schedules

- Compute the next run from the calendar in a named zone. A day does not always have 24 hours.
- Store the time of the run that you intend, not the time at which it started. See [add-scheduled-job.md](../recipes/add-scheduled-job.md).

### Test

- Use `testing/synctest` for code that waits. `time.Now`, timers and context deadlines all use the fake clock of the bubble.
- Use a clock from [testutil](../reference/exampleservice/internal/testutil/testutil.go) for code that only reads the time.
- Do not write a fixture that expires on a calendar date. Compute it from the clock of the test.

## Common Mistakes And Forbidden Patterns

- `time.Local` in a decision.
- An integer named `timeout`.
- A sleep in a test outside a bubble.
- An expiry check without a clock parameter. Its test becomes false on a later date.

## Verification And Proof

- `grep -rnE 'time\.(Now|Since|Until)\(' internal/core` finds nothing.
- The tests pass with `TZ=Pacific/Auckland make test`.
