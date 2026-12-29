# Recipe: Add Background Worker

Use this when the process needs a loop that runs beside its main work.

## Files To Touch

- a module for the loop
- `crates/service/src/lib.rs` to start and drain it
- `crates/service/src/metrics.rs`
- tests for one iteration and for stopping

## Steps

1. Decide whether the work belongs in this process. Heavy or independent work deserves its own binary.
2. Write one iteration as a function that returns a `Result`. Test it alone.
3. Write the loop around it:

   ```rust
   let mut ticks = interval(PERIOD);
   ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
   while stop.run_until_cancelled(ticks.tick()).await.is_some() {
       if let Err(error) = run_once().await {
           error!(error_type = "storage", error = &error as &dyn Error, "iteration failed; will retry");
       }
   }
   ```

4. Start it from `lib.rs` with `tasks.spawn`. The process waits for it at the end, and stops when it ends early. For work that may end while the service continues, use `TaskTracker`.
5. Decide what several replicas do. Make the work safe to repeat, or take a lock. See [add-scheduled-job.md](add-scheduled-job.md).
6. Bound each iteration: a time limit, and a batch size for rows.
7. Record the last success time, the duration, and the failures in metrics. A stalled loop and a loop that becomes slower are then visible.

## Invariants

- The loop has an owner and stops when the token is cancelled.
- An iteration that has started finishes or rolls back.
- A failed iteration does not end the loop.
- The loop has no iteration limit. Each iteration has a time limit.

## Proof

- A test cancels the token and checks that the loop returns.
- A test with paused time checks the interval.
- The process test still exits with 0.
- `make verify`

Example: [`maintenance.rs`](../reference/exampleservice/crates/service/src/maintenance.rs).
