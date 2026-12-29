using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.Mvc.Testing;
using Microsoft.AspNetCore.TestHost;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.DependencyInjection.Extensions;
using Microsoft.Extensions.Diagnostics.HealthChecks;
using Microsoft.Extensions.Logging;
using Microsoft.Extensions.Time.Testing;

using Orders.Core.Idempotency;
using Orders.Core.Orders;
using Orders.UnitTests.Fakes;

namespace Orders.UnitTests.Transport;

/// <summary>
/// The real host with fakes behind the Core ports
/// (csharp/quality/testing.md). The pipeline, the options validation and the
/// serialization are the production ones. Nothing uses a database or a network.
/// </summary>
public class OrdersApiFactory : WebApplicationFactory<Program>
{
    public InMemoryOrderRepository Repository { get; } = new();

    public CapturingLoggerProvider Logs { get; } = new();

    public FakeTimeProvider Time { get; } = new(new DateTimeOffset(2026, 7, 1, 12, 0, 0, TimeSpan.Zero));

    /// <summary>Settings on top of the committed files.</summary>
    protected virtual Dictionary<string, string?> Settings { get; } = [with(StringComparer.Ordinal)];

    protected override void ConfigureWebHost(IWebHostBuilder builder)
    {
        ArgumentNullException.ThrowIfNull(builder);
        builder.UseSetting("Server:DrainDelay", "00:00:00"); // The clock stands still.
        foreach (var (key, value) in Settings)
        {
            builder.UseSetting(key, value);
        }

        builder.ConfigureLogging(logging => logging.AddProvider(Logs));

        // These run after Program.cs and replace the PostgreSQL adapters.
        builder.ConfigureTestServices(services =>
        {
            services.Replace(ServiceDescriptor.Singleton<IOrderRepository>(Repository));
            services.Replace(ServiceDescriptor.Singleton<IIdempotencyRunner>(new InMemoryIdempotencyRunner()));
            services.Replace(ServiceDescriptor.Singleton<TimeProvider>(Time));
            services.Configure<HealthCheckServiceOptions>(options =>
                options.Registrations.Remove(options.Registrations.Single(check => check.Name == "database")));
        });
    }
}

/// <summary>The same host with real token validation against an in-memory issuer.</summary>
public class JwtApiFactory : OrdersApiFactory
{
    public TestIssuer Issuer { get; } = new();

    protected override void ConfigureWebHost(IWebHostBuilder builder)
    {
        base.ConfigureWebHost(builder);
        foreach (var (key, value) in TestIssuer.Settings)
        {
            builder.UseSetting(key, value);
        }

        builder.ConfigureTestServices(Issuer.Configure);
    }

    protected override void Dispose(bool disposing)
    {
        base.Dispose(disposing); // It stops the host, which uses the issuer.
        if (disposing)
        {
            Issuer.Dispose();
        }
    }
}
