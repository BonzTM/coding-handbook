# Recipe: Add Background Worker

Use this when a process does work that no request waits for. For events, use [add-event-consumer.md](add-event-consumer.md). For a schedule, use [add-scheduled-job.md](add-scheduled-job.md). Rules: [context-and-concurrency.md](../foundations/context-and-concurrency.md).

## Files To Touch

- the package that owns the work
- `cmd/<app>/main.go`: `Process.Tasks`
- `internal/config/` for the interval and the limits

## Steps

1. Write one unit of work: `func (w *Worker) RunOnce(ctx context.Context) error`.
2. Add it as a task: `runtime.Every(interval, "name", w.RunOnce, logger)`. For another trigger, write a `runtime.Task` that returns when its context ends.
3. Give each unit a timeout and a limit on its size. Work through a backlog in batches.
4. Make a repeated unit harmless. The process can stop in the middle.
5. Record the age of the oldest open item.

## Invariants

- `Process` owns the goroutine and waits for it.
- A failed unit is a warning and a retry at the next interval. It does not end the process.
- Two instances can run the unit at the same time. Lock the rows with `FOR UPDATE SKIP LOCKED`, or accept it.

## Proof

- A test in a `synctest` bubble: it runs at the interval, continues after an error, and ends with its context.
- `make verify`
