# Recipe: Add Background Worker

Use this for work that runs beside the requests: a queue, polling, a retry. For a time schedule, use [add-scheduled-job.md](add-scheduled-job.md). For events, use [add-event-consumer.md](add-event-consumer.md).

## Files To Touch

- the unit of work in `src/Orders.Core/`
- `<Name>Service.cs` in Infrastructure, or in the host when it needs nothing from there
- the registration with `AddHostedService<T>()`
- a readiness check, if requests need the worker
- `tests/Orders.UnitTests/`

## Steps

1. Put the work into a method that handles one item. The `BackgroundService` has only the loop.
2. Create a DI scope for each item. A singleton cannot take a `DbContext`.
3. Write the loop. `stoppingToken` ends the wait for the next item, not the item in progress. Check it at the start of each round, because the reader returns all waiting items first, also after the stop:

   ```csharp
   protected override async Task ExecuteAsync(CancellationToken stoppingToken)
   {
       await foreach (var email in emails.ReadAllAsync(stoppingToken))
       {
           stoppingToken.ThrowIfCancellationRequested(); // the reader returns all waiting items first
           try
           {
               using var timeout = new CancellationTokenSource(_itemTimeout, time);
               await using var scope = scopes.CreateAsyncScope();
               await scope.ServiceProvider.GetRequiredService<IEmailSender>().SendAsync(email, timeout.Token);
           }
   #pragma warning disable CA1031 // The loop is the boundary. One failed item must not stop the others.
           catch (Exception exception)
   #pragma warning restore CA1031
           {
               LogSendFailed(exception);
           }
       }
   }
   ```

4. Set the timeout of one item below the [shutdown budget](../../platform/operations.md#deadlines).
5. Decide for each failure: try again with a limit and jitter, record it for an operator, or stop the host. An exception that leaves `ExecuteAsync` stops the host, and the platform starts it again. That is right for a state that the loop cannot repair.
6. Make the item safe to run twice. A crash can happen after the effect.
7. Decide about readiness. Work that is only late needs an alert, not a failed probe.
8. Count the items by outcome, and measure what waits.

## Invariants To Preserve

- The queue in memory is bounded, and its content is lost in a crash. Work that must survive belongs into the [outbox](../services/eventing-and-messaging.md#outbox-and-relay).
- The loop never ends silently.
- One failure has one log record.

## Proof

- A test of the unit of work without a host.
- A failing item: the next one is still handled.
- A stop test with several waiting items: start, stop during the first one, and assert that the item finishes, that no other starts, and that the stop ends in the budget.
- Waits run with `FakeTimeProvider`.
- `pwsh ./verify.ps1`
