# Recipe: Add Background Worker

Use this when a process polls, cleans up, relays or retries work beside its requests. [`workers/polling.py`](../reference/exampleservice/src/exampleservice/workers/polling.py) is the loop. Do not write another one.

This handbook has no broker consumer to copy. For messages, read [eventing and messaging](../services/eventing-and-messaging.md) first and prove settlement in your project.

## Files To Touch

- the module that owns the work, with one `async` method that does one pass
- `src/<app>/main.py` to create the `PollingWorker` and add it to the `workers` list of `create_app()`
- `src/<app>/config.py` for the interval
- a unit test for the pass, and an integration test if it uses SQL

## Steps

1. Write the pass. It does one batch or claims one item, commits, and returns `True` if more work is waiting.
2. Make a repeated pass safe. A crash can happen after the commit.
3. Every replica runs the loop. For independent items, claim rows with `FOR UPDATE SKIP LOCKED`. If the order matters or only one replica may work, take `pg_try_advisory_xact_lock` at the start of the pass, and end the pass without it.
4. Count an attempt with the item, in a short transaction before the work. After [five attempts](../../platform/events.md#retry-and-dead-letters), store the item as failed. Otherwise one bad item blocks every later one.
5. If the work fails, call `ping()` once. If it fails too, take the count back and raise. Otherwise an outage turns every item into a failed one.
6. Give the pass a timeout that is shorter than [the in-flight budget](../../platform/operations.md#deadlines). At shutdown, `_worker_budget()` gives a pass the drain delay plus that budget, counted from the signal.
7. Give `PollingWorker` the check of the dependency that every pass needs. The loop uses it to report an outage as `outage` and a defect as `failure` with a stack trace.
8. Add the worker to the `workers` list. The lifespan starts each one with `supervise()` and stops all of them with `finish_within()`.

## Invariants To Preserve

- Only a stop request ends the loop. A failed pass, a hung pass or a number of passes does not.
- Failures back off with jitter up to 60 seconds, without a limit on their number. The interval has jitter too, so that replicas do not start together.
- The drain stops new passes at once and lets the current one finish.
- If the loop itself dies, `/livez` fails and the platform restarts the process.

## Proof

```bash
uv run pytest tests/unit/workers
make test-integration
```

Prove a failed pass, an outage, a hung pass, a stop during a pass and a stop that runs out of time. Prove that two workers do not take the same row.
