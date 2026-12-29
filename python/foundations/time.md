# Time

Clocks, deadlines and calendars.

## Default Approach

| Need | Use |
|---|---|
| "now" for a decision, a record or a timestamp | an injected `Clock` that returns an aware UTC `datetime` |
| elapsed time or a deadline | `time.monotonic()` or `asyncio.timeout()`, because the wall clock can jump |
| a human calendar rule, such as 09:00 in New York | `zoneinfo.ZoneInfo` with an IANA name |

### Clock

```python
class Clock(Protocol):
    def now(self) -> datetime: ...
```

`SystemClock` in `main.py` calls `datetime.now(UTC)`. No other production code reads the wall clock. Tests use `FixedClock` from `tests/fakes.py`. Inject `sleep` separately, and only into code that waits.

### Instants

- Store, log and send UTC. Convert an aware value with `astimezone(UTC)` at the boundary.
- Reject a naive value. Do not guess its zone, and do not attach one with `replace(tzinfo=...)`.
- Compare aware values only. Never remove `tzinfo` to make a comparison work.
- Ruff `DTZ` finds `utcnow()` and a naive `now()`.

### Calendar Rules

- Store the zone name with the local schedule. Do not store the current offset, because daylight saving and laws change it.
- Decide what happens at a local time that does not exist or exists twice. `fold` [selects one of the two](https://docs.python.org/3/library/zoneinfo.html).
- The zone of the host is never a default.

### Durations And Deadlines

- Use `timedelta` in the code. Put the unit in the name of a number: `timeout_seconds`, `timeoutMillis`.
- Turn an absolute deadline from outside into the remaining time once, not below zero. Pass the rest down. Retries share it.
- Calculate a fixed interval from monotonic time, and a calendar time from the zone. Convert the result to UTC.
- Every wait has a limit and can be cancelled.

## Common Mistakes And Forbidden Patterns

- A difference of two wall clock times as a duration.
- A fixed offset in place of a zone.
- A number named `timeout` without a unit.
- A real sleep, today's date or a date that will pass in a test.

## Verification And Proof

```bash
uv run ruff check .
uv run pytest tests/unit
```

Test both daylight saving changes for a calendar rule. Prove on PostgreSQL that a stored instant comes back equal and aware.

Related: [concurrency and asyncio](concurrency-and-asyncio.md), [add scheduled job](../recipes/add-scheduled-job.md).
