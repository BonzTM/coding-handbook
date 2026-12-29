# Recipe: Add External Client

Use this to call another HTTP service. [resilience.md](../operations/resilience.md) explains the values. For events, use [add-event-publisher.md](add-event-publisher.md) or [add-event-consumer.md](add-event-consumer.md).

## Files To Touch

- `src/Orders.Core/Ports/I<Name>.cs` — the port
- `src/Orders.Infrastructure/Clients/<Name>Client.cs` — the client and its wire types
- `src/Orders.Infrastructure/Clients/<Name>Options.cs` and `appsettings.json` ([add-config-key.md](add-config-key.md))
- the registration method of Infrastructure
- `Directory.Packages.props` for `Microsoft.Extensions.Http.Resilience`, if it is new
- `tests/Orders.UnitTests/Clients/`

## Steps

1. Write the port in Core, named for the need: `IPaymentGateway.AuthorizeAsync(...)`. It uses Core types.
2. Write a class that takes `HttpClient`. Map its wire types to Core types there and nowhere else. Read answers with a tolerant [JSON context](../foundations/serialization.md#unknown-member-policy-is-explicit).
3. Dispose every `HttpResponseMessage`. The connection returns to the pool only then. For a large body, use `HttpCompletionOption.ResponseHeadersRead` and stream it.
4. Translate a dependency that is down to `DependencyUnavailableException`. `ProblemExceptionHandler` maps it to 503. The timeout of the handler, an open breaker and a full limit are Polly exceptions, and without the translation they give a 500:

   ```csharp
   private static bool IsUnavailable(Exception exception) => exception switch
   {
       ExecutionRejectedException => true, // a timeout, an open breaker or a full limit
       HttpRequestException { StatusCode: null or >= HttpStatusCode.InternalServerError } => true,
       HttpRequestException { StatusCode: HttpStatusCode.RequestTimeout or HttpStatusCode.TooManyRequests } => true,
       _ => false,
   };
   ```

   Let a cancellation pass. It means that the deadline of the request ended, which gives 504. A refused request, for example a 400, is a result of the domain or a defect of this service.
5. Register the client. `DisableForUnsafeHttpMethods` needs `using Microsoft.Extensions.Http.Resilience;`.

   ```csharp
   services.AddHttpClient<IPaymentGateway, PaymentGatewayClient>((provider, client) =>
       {
           client.BaseAddress = provider.GetRequiredService<IOptions<PaymentGatewayOptions>>().Value.BaseAddress;
           client.Timeout = Timeout.InfiniteTimeSpan; // the handler below owns every timeout
       })
       .AddStandardResilienceHandler()
       .Configure((options, provider) =>
       {
           options.AttemptTimeout.Timeout = TimeSpan.FromSeconds(3);
           options.TotalRequestTimeout.Timeout = TimeSpan.FromSeconds(9); // inside the deadline of the request
           options.Retry.MaxRetryAttempts = 2; // after the first attempt: three in total
           options.Retry.Delay = TimeSpan.FromMilliseconds(200);
           options.RetryInsideTheTotalTimeout(provider.GetRequiredService<TimeProvider>());
           options.Retry.DisableForUnsafeHttpMethods(); // last, because it wraps the rule above
       });
   ```

   The handler follows every `Retry-After`. This rule stops a retry whose wait does not fit into the total timeout:

   ```csharp
   private static readonly ResiliencePropertyKey<DateTimeOffset> _endsAt = new("total-timeout-ends-at");

   /// <summary>
   /// The handler follows every Retry-After. A wait that ends after the total timeout
   /// holds the request for nothing, so such an answer ends the call at once.
   /// </summary>
   private static void RetryInsideTheTotalTimeout(this HttpStandardResilienceOptions options, TimeProvider time)
   {
       options.TotalRequestTimeout.TimeoutGenerator = args =>
       {
           args.Context.Properties.Set(_endsAt, time.GetUtcNow() + options.TotalRequestTimeout.Timeout);
           return ValueTask.FromResult(options.TotalRequestTimeout.Timeout);
       };
       options.Retry.ShouldHandle = args => ValueTask.FromResult(
           HttpClientResiliencePredicates.IsTransient(args.Outcome)
           && time.GetUtcNow() + RequestedWait(args.Outcome.Result, time) < args.Context.Properties.GetValue(_endsAt, default));
   }

   private static TimeSpan RequestedWait(HttpResponseMessage? response, TimeProvider time)
       => response?.Headers.RetryAfter switch
       {
           { Delta: { } delta } => delta,
           { Date: { } date } => date - time.GetUtcNow(),
           _ => TimeSpan.Zero,
       };
   ```

6. For a write that must be retried, send an `Idempotency-Key` that the other service supports. Only then allow the retry.
7. For a call as this service, get a token with the client credentials grant, and cache it until shortly before it expires. Do not forward the token of the user.
8. Add the meter `Polly` and the HttpClient instrumentation in `AddServiceTelemetry()`. They give the calls, the duration and the retries of each dependency.

## Invariants To Preserve

- One typed client for each dependency, always through `IHttpClientFactory`. A client that you create for each call uses up the sockets, and one that lives forever never sees a DNS change.
- Do not keep a typed client in a singleton. It would keep its handler, and with it the old address.
- The base address comes from validated options, never from input.
- The token of the caller goes into every call.
- No secret and no body in a log.
- A wire type of the other service never leaves the client class.

## Proof

Use a fake `HttpMessageHandler`. No network is necessary. [ExternalClientTests](../reference/exampleservice/tests/Orders.UnitTests/Recipes/ExternalClientTests.cs) has the complete client, the registration and these tests:

- The request has the expected path, headers and body, and the answer becomes the Core type. An unknown member in the answer changes nothing.
- A 401, a 404 and broken JSON give the documented result.
- Resolve the client from the real registration with `ConfigurePrimaryHttpMessageHandler`: a failing `GET` makes three calls, a failing `POST` one, and a `Retry-After` beyond the total timeout one.
- A handler that waits forever gives `DependencyUnavailableException` after the attempt timeout, and the endpoint answers 503. A cancelled token ends the call at once.
- The start fails without the base address.
- `pwsh ./verify.ps1`
