# Time

Rules for clocks, instants, and durations that keep behavior deterministic in tests and correct in every time zone.

## Default Approach

Time is an input. `core` receives it through a trait. Tests control it.

### Library

Use [`jiff`](https://docs.rs/jiff). It has separate types for an instant, a zoned date and time, and a civil date, and it handles daylight saving changes correctly. `jiff-sqlx` connects it to SQLx.

| Meaning | Type |
|---|---|
| a moment, for storage and wire use | `jiff::Timestamp` |
| a moment shown to a person in a place | `jiff::ZonedDateTime` |
| a date without a time, such as a birthday | `jiff::civil::Date` |
| a length of time in code | `std::time::Duration` |
| elapsed time in this process | `std::time::Instant`, or `tokio::time::Instant` in async code that tests pause |

`chrono` and `time` are acceptable in a repository that already uses them. Do not mix two of them in one crate.

### Inject The Clock

```rust
pub trait Ambient: Debug + Send + Sync {
    fn now(&self) -> Timestamp;
    fn new_widget_id(&self) -> WidgetId;
}
```

- `core` takes `Arc<dyn Ambient>`: what it needs from the outside and cannot repeat, the time and new identifiers. The service crate supplies the real values. Tests supply fixed ones.
- [../templates/core-clippy.toml](../templates/core-clippy.toml) makes `Timestamp::now()` and `SystemTime::now()` lint failures in `core`.
- Read the clock once per operation and pass the value on. Two reads give two different answers.

Adapters may use `Instant::now()` to measure latency. A measurement is not a business rule.

### Store And Send UTC

- Store instants as `TIMESTAMPTZ`. Send them as RFC 3339 text with `Z`. `Timestamp` serializes that way.
- Convert to a time zone only for display, with a zone the user chose. Never use the server's zone.
- PostgreSQL keeps microseconds and `jiff` keeps nanoseconds. Truncate when you create the value. Otherwise the response to a create differs from the next read. See `now` in [`service.rs`](../reference/exampleservice/crates/core/src/service.rs).

### Durations And Deadlines

- Use `Duration`, never a bare number of seconds. If a wire format needs a number, put the unit in the field name: `retry_after_seconds`.
- Name constants by meaning and say why the value fits: `const FETCH_TIMEOUT: Duration = Duration::from_secs(3);`.
- Use `Instant` for elapsed time. A wall clock can move backward.
- Compute a deadline once and pass it down. Do not restart a full timeout at each step.

### Schedules

- For a fixed interval, use `tokio::time::interval` with `MissedTickBehavior::Delay`. The default, `Burst`, runs the missed ticks back to back after a pause.
- For a calendar schedule, prefer the platform's scheduler. It runs one instance and records history. See [../recipes/add-scheduled-job.md](../recipes/add-scheduled-job.md).
- Calendar arithmetic needs a zone. "Every day at 09:00" is not "every 24 hours".

### Testing

- Test `core` with a manual clock that you advance.
- Test async waits with `#[tokio::test(start_paused = true)]`. The runtime moves its clock forward when every task is idle, so a five-minute backoff finishes at once. It needs Tokio's `test-util` feature in `[dev-dependencies]`.
- Paused time affects `tokio::time` only. It does not change `std::time::Instant`, a real socket, or a database.

## Common Mistakes And Forbidden Patterns

- `Timestamp::now()` inside a domain function.
- A timestamp compared for equality after a round trip through storage with lower precision.
- A `DateTime` without a zone in a database column or JSON field.
- `Duration` arithmetic that can underflow. Use `saturating_sub` or `checked_sub`.
- `sleep` in a test to wait for work. Wait for the event itself.

## Verification And Proof

- `make lint` passes, which proves that `core` reads no clock.
- Tests for expiry advance the clock to one step before the limit and to the limit.
- A database test compares a created value with the value read back.

## Where To Go Next

- Cancelling waits: [async-and-cancellation.md](async-and-cancellation.md)
- Timeouts for outside calls: [../operations/resilience.md](../operations/resilience.md)
