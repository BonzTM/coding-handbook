# Time

How to read clocks, store instants and wait, so that code is correct in every zone and tests do not sleep.

## Default Approach

- Inject `TimeProvider`. `Program.cs` registers `TimeProvider.System` once. Do not write your own `IClock`.
- No other code calls `DateTime.Now`, `DateTime.UtcNow` or `DateTimeOffset.UtcNow`. `DateTime.Now` also depends on the zone of the server.

| Need | Use |
|---|---|
| an instant | `time.GetUtcNow()` |
| a duration | `time.GetTimestamp()` and `time.GetElapsedTime(start)` |
| a delay | `Task.Delay(delay, time, cancellationToken)` |
| repeated work | `new PeriodicTimer(interval, time)` |
| a timeout | `new CancellationTokenSource(timeout, time)` |

### Types

- An instant is a `DateTimeOffset`. `DateTime` compares its ticks and ignores its `Kind`, so a local and a UTC value compare wrongly.
- A date without a time is `DateOnly`. A time of day is `TimeOnly`. Do not use midnight for a date.
- A duration is a `TimeSpan`, never a number. A field that must be a number names its unit, for example `TimeoutMillis`.

### Store And Transmit UTC

- Store, log and send instants in UTC. PostgreSQL uses `timestamptz`, and Npgsql accepts only offset zero for it.
- PostgreSQL keeps microseconds, and .NET has 100 nanoseconds. Cut an instant to microseconds before you store it. The first response otherwise differs from every later read.
- Reject a timestamp without an offset at the boundary.
- Convert to a zone only for display, with a zone of the user or the tenant. Never use the zone of the server for a decision.

### Time Zones

- Store and use IANA names: `TimeZoneInfo.FindSystemTimeZoneById("America/Chicago")`. They work on every system.
- An offset is not a zone. It knows no summer time.
- Convert a Windows name from an old system with `TryConvertWindowsIdToIanaId`. Do not store it.
- The image needs ICU and time zones ([deployment.md](../operations/deployment.md#runtime-image)).

### Durations

The wall clock can jump when it synchronizes, so do not subtract two instants to measure code. A timestamp never jumps. It has no meaning outside the process, so never store it. Without a `TimeProvider`, use `Stopwatch.GetTimestamp()`.

### Timers

```csharp
using var timer = new PeriodicTimer(TimeSpan.FromMinutes(5), time);
while (await timer.WaitForNextTickAsync(stoppingToken))
{
    await reconciler.RunOnceAsync(stoppingToken);
}
```

- A slow run does not cause a burst, because the timer keeps at most one missed tick.
- `WaitForNextTickAsync` throws at shutdown. The host expects that.
- Do not use `System.Threading.Timer` or a loop in `Task.Run`. They ignore the clock and the shutdown.
- For a job, follow [add-scheduled-job.md](../recipes/add-scheduled-job.md).

### Tests

Use `FakeTimeProvider` and `Advance` ([testing.md](../quality/testing.md#clock-control)). Test both sides of a limit: one tick before it and at it. Give "now" a fixed value, so that the output is the same in each run.

## Common Mistakes And Forbidden Patterns

- A direct call of the system clock in Core.
- `DateTime` for an instant.
- A stored offset or Windows name in place of a zone.
- A subtraction of two wall-clock values as a duration.
- A timeout as an `int`.
- A sleep in a test.

## Verification And Proof

- A search finds `UtcNow` and `DateTime.Now` only in tests and in `Program.cs`.
- Tests of expiry and schedules use `FakeTimeProvider` and run in milliseconds.
- The create response and a later read show the same instant.
- Run `pwsh ./verify.ps1`. CI runs it on three systems.
