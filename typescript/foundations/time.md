# Time

Clocks, instants, timers and schedules.

## Default Approach

Store and send UTC instants. Inject the clock. Keep calendar rules explicit.

### Clock

- Core logic takes a [clock](../reference/exampleservice/src/core/clock.ts) with `now(): Date`. Only composition uses the system clock. Tests use the [fake clock](../reference/exampleservice/src/testutil/fake-clock.ts).
- `now()` returns a new value, so a caller cannot change shared state.
- Read the time once for each operation and pass it on. Related records then agree.
- Make the equality rule visible, for example `expiresAt.getTime() <= clock.now().getTime()`.

### Instants And Calendar Values

- An instant, a local date, a local time, a time zone and a recurrence rule are different types.
- Do not store an appointment as an instant until its zone and daylight-saving policy are known. Store the IANA zone beside it.
- Store instants as `timestamptz`. Send them as RFC 3339 UTC. Never depend on the time zone of the host.

### Parse And Format

- Accept only documented formats, through a schema. `new Date(string)` guesses.
- Format for people at the UI edge, with an explicit locale and zone.
- `Date` is mutable. Copy a date that you keep, and compare epoch values.
- Use the `Temporal` API of Node.js for calendar rules: zones, daylight saving and recurrence. Keep `Date` for instants, because `pg` and the libraries return it.
- `Temporal` needs `ESNext.Temporal` in `lib` of `tsconfig.json`. Do not send it to a browser without a polyfill decision.

### Durations

- Put the unit in the name, for example `timeoutMs`. Validate the bounds.
- Measure elapsed time with `performance.now()`. The wall clock can jump.

### Timers And Schedules

- Every timer has an owner and a cleanup path.
- A long `setTimeout` is not a durable schedule. Persist the intent, and use a scheduler or a queue.
- Prevent overlap, or define what it means. Decide what happens after a clock change, a missed run, a restart, a duplicate run and a daylight-saving change.
- Scheduled work is idempotent.

## Common Mistakes And Forbidden Patterns

- A timestamp without a zone in storage or in an API.
- Epoch milliseconds, elapsed milliseconds and seconds in fields without a unit.
- A fake global clock where the injected clock proves the behavior.

## Verification And Proof

- Core tests use the fake clock. A search finds no unexplained `Date.now()` or `new Date()` in core code.
- Serialization tests pin the UTC format and reject an ambiguous input.
- A database test proves that `timestamptz` returns the same instant.
- Timer tests use Vitest fake timers, only where the timer itself is the subject. They call `vi.advanceTimersByTimeAsync`, never a sleep, and restore real timers after each test. They cover cancellation, cleanup, overlap and a missed run.
- Tests cover equality at expiry, and leap days and daylight-saving gaps and folds where a local calendar matters. Name the locale and the zone.

Related: [async and cancellation](async-and-cancellation.md), [serialization](serialization.md), and [Vitest timers](https://vitest.dev/guide/mocking/timers).
