using System.Net;
using System.Net.Http.Headers;

using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Http.Resilience;
using Microsoft.Extensions.Options;

using Orders.Core;

using Polly;

using Xunit;

namespace Orders.UnitTests.Recipes;

/// <summary>The client of csharp/recipes/add-external-client.md, and the tests that it asks for.</summary>
public sealed class ExternalClientTests
{
    private readonly ShiftedTime _time = new();
    private int _calls;

    [Theory]
    [InlineData(HttpStatusCode.ServiceUnavailable, true, 3)]
    [InlineData(HttpStatusCode.TooManyRequests, true, 3)]
    [InlineData(HttpStatusCode.BadRequest, true, 1)]
    [InlineData(HttpStatusCode.ServiceUnavailable, false, 1)]
    public async Task OnlyASafeRequest_IsRetried(HttpStatusCode status, bool isRead, int expectedCalls)
    {
        await using var services = CreateServices((_, _) => Task.FromResult(new HttpResponseMessage(status)));

        await Assert.ThrowsAnyAsync<Exception>(() => CallAsync(services, isRead, TestContext.Current.CancellationToken));

        Assert.Equal(expectedCalls, _calls);
    }

    /// <summary>The total timeout is nine seconds, and the first attempt has already used some of them.</summary>
    [Theory]
    [InlineData(0, 0, 3)]
    [InlineData(60, 0, 1)]
    [InlineData(8, 2, 1)]
    public async Task RetryAfter_IsFollowedOnlyWhenItFits(int seconds, int elapsed, int expectedCalls)
    {
        await using var services = CreateServices((_, _) =>
        {
            _time.Shift += TimeSpan.FromSeconds(elapsed);
            return Task.FromResult(new HttpResponseMessage(HttpStatusCode.ServiceUnavailable)
            {
                Headers = { RetryAfter = new RetryConditionHeaderValue(TimeSpan.FromSeconds(seconds)) },
            });
        });

        await Assert.ThrowsAsync<DependencyUnavailableException>(
            () => CallAsync(services, isRead: true, TestContext.Current.CancellationToken)
                .WaitAsync(TimeSpan.FromSeconds(5), TestContext.Current.CancellationToken));

        Assert.Equal(expectedCalls, _calls);
    }

    [Fact]
    public async Task RefusedRequest_IsADefectOfThisService()
    {
        await using var services = CreateServices(
            (_, _) => Task.FromResult(new HttpResponseMessage(HttpStatusCode.BadRequest)));

        await Assert.ThrowsAsync<HttpRequestException>(
            () => CallAsync(services, isRead: true, TestContext.Current.CancellationToken));
    }

    /// <summary>The timeout of the handler is neither an HttpRequestException nor a cancellation.</summary>
    [Fact]
    public async Task HangingDependency_IsUnavailable()
    {
        await using var services = CreateServices(HangAsync);

        var error = await Assert.ThrowsAsync<DependencyUnavailableException>(
            () => CallAsync(services, isRead: false, TestContext.Current.CancellationToken));

        Assert.IsAssignableFrom<ExecutionRejectedException>(error.InnerException);
    }

    /// <summary>The deadline of the request ended. The timeout middleware answers it with 504.</summary>
    [Fact]
    public async Task CancelledCaller_IsNotAnUnavailableDependency()
    {
        using var deadline = new CancellationTokenSource();
        await using var services = CreateServices(async (request, token) =>
        {
            await deadline.CancelAsync();
            return await HangAsync(request, token);
        });

        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => CallAsync(services, isRead: true, deadline.Token));
    }

    private static async Task CallAsync(ServiceProvider services, bool isRead, CancellationToken cancellationToken)
    {
        var gateway = services.GetRequiredService<IPaymentGateway>();
        if (isRead)
        {
            await gateway.IsPaidAsync("order-1", cancellationToken);
        }
        else
        {
            await gateway.AuthorizeAsync("order-1", cancellationToken);
        }
    }

    private static async Task<HttpResponseMessage> HangAsync(HttpRequestMessage request, CancellationToken cancellationToken)
    {
        await Task.Delay(Timeout.Infinite, cancellationToken);
        throw new InvalidOperationException("The wait has no end.");
    }

    /// <summary>The real registration, with a stub in place of the network and short waits.</summary>
    private ServiceProvider CreateServices(
        Func<HttpRequestMessage, CancellationToken, Task<HttpResponseMessage>> respond)
    {
        var services = new ServiceCollection();
        services.AddSingleton<TimeProvider>(_time);
        services.AddPaymentGateway();
        services.Configure<PaymentGatewayOptions>(options => options.BaseAddress = new Uri("https://payments.test"));
        services.ConfigureHttpClientDefaults(http => http.ConfigurePrimaryHttpMessageHandler(() => new StubHandler(
            (request, token) =>
            {
                Interlocked.Increment(ref _calls);
                return respond(request, token);
            })));
        services.PostConfigureAll<HttpStandardResilienceOptions>(options =>
        {
            options.AttemptTimeout.Timeout = TimeSpan.FromMilliseconds(100);
            options.Retry.Delay = TimeSpan.FromMilliseconds(1);
        });
        return services.BuildServiceProvider();
    }
}

/// <summary>The handler waits on the clock of the container, so a clock that stands still would stop its retries.</summary>
internal sealed class ShiftedTime : TimeProvider
{
    public TimeSpan Shift { get; set; }

    public override DateTimeOffset GetUtcNow() => base.GetUtcNow() + Shift;
}

public interface IPaymentGateway
{
    Task<bool> IsPaidAsync(string orderId, CancellationToken cancellationToken);

    Task AuthorizeAsync(string orderId, CancellationToken cancellationToken);
}

public sealed class PaymentGatewayOptions
{
    public Uri? BaseAddress { get; set; }
}

public sealed record PaymentResponse(bool IsPaid);

public sealed class PaymentGatewayClient(HttpClient client) : IPaymentGateway
{
    public Task<bool> IsPaidAsync(string orderId, CancellationToken cancellationToken)
        => SendAsync(HttpMethod.Get, orderId, cancellationToken);

    public Task AuthorizeAsync(string orderId, CancellationToken cancellationToken)
        => SendAsync(HttpMethod.Post, orderId, cancellationToken);

    private async Task<bool> SendAsync(HttpMethod method, string orderId, CancellationToken cancellationToken)
    {
        using var request = new HttpRequestMessage(method, $"/payments/{Uri.EscapeDataString(orderId)}");
        try
        {
            using var response = await client.SendAsync(request, cancellationToken);
            response.EnsureSuccessStatusCode();
            var payment = await response.Content.ReadFromJsonAsync<PaymentResponse>(cancellationToken);
            return payment!.IsPaid;
        }
        catch (Exception exception) when (IsUnavailable(exception))
        {
            throw new DependencyUnavailableException("payments", exception);
        }
    }

    private static bool IsUnavailable(Exception exception) => exception switch
    {
        ExecutionRejectedException => true, // a timeout, an open breaker or a full limit
        HttpRequestException { StatusCode: null or >= HttpStatusCode.InternalServerError } => true,
        HttpRequestException { StatusCode: HttpStatusCode.RequestTimeout or HttpStatusCode.TooManyRequests } => true,
        _ => false,
    };
}

public static class PaymentGatewayExtensions
{
    private static readonly ResiliencePropertyKey<DateTimeOffset> _endsAt = new("total-timeout-ends-at");

    public static void AddPaymentGateway(this IServiceCollection services)
    {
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
    }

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
}

internal sealed class StubHandler(
    Func<HttpRequestMessage, CancellationToken, Task<HttpResponseMessage>> respond) : HttpMessageHandler
{
    protected override Task<HttpResponseMessage> SendAsync(
        HttpRequestMessage request, CancellationToken cancellationToken)
        => respond(request, cancellationToken);
}
