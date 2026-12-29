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
4. Decide what the caller gets for each failure. A rejected request is a domain result. A dependency that is down is a typed exception that the host maps to 503.
5. Register the client. `DisableForUnsafeHttpMethods` needs `using Microsoft.Extensions.Http.Resilience;`.

   ```csharp
   services.AddHttpClient<IPaymentGateway, PaymentGatewayClient>((provider, client) =>
       {
           client.BaseAddress = provider.GetRequiredService<IOptions<PaymentGatewayOptions>>().Value.BaseAddress;
           client.Timeout = Timeout.InfiniteTimeSpan; // the handler below owns every timeout
       })
       .AddStandardResilienceHandler(options =>
       {
           options.AttemptTimeout.Timeout = TimeSpan.FromSeconds(3);
           options.TotalRequestTimeout.Timeout = TimeSpan.FromSeconds(9); // inside the deadline of the request
           options.Retry.MaxRetryAttempts = 2; // after the first attempt: three in total
           options.Retry.Delay = TimeSpan.FromMilliseconds(200);
           options.Retry.DisableForUnsafeHttpMethods();
       });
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

Use a fake `HttpMessageHandler`. No network is necessary:

```csharp
internal sealed class StubHandler(Func<HttpRequestMessage, HttpResponseMessage> respond) : HttpMessageHandler
{
    protected override Task<HttpResponseMessage> SendAsync(
        HttpRequestMessage request, CancellationToken cancellationToken)
        => Task.FromResult(respond(request));
}
```

- The request has the expected path, headers and body, and the answer becomes the Core type. An unknown member in the answer changes nothing.
- A 401, a 404 and broken JSON give the documented result.
- Resolve the client from the real registration with `ConfigurePrimaryHttpMessageHandler`: a failing `GET` makes three calls, and a failing `POST` one.
- A handler that waits forever ends at the attempt timeout. A cancelled token ends it at once.
- The start fails without the base address.
- `pwsh ./verify.ps1`
