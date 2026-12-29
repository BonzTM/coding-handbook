using System.Text.Json;

using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Logging;

using Orders.Api.Telemetry;
using Orders.UnitTests.Transport;

using Xunit;

namespace Orders.UnitTests.Telemetry;

/// <summary>What the host's logging configuration lets through.</summary>
public sealed class LogOutputTests
{
    [Fact]
    public void AuditRecords_SurviveALogLevelOfError()
    {
        using var factory = new QuietFactory();
        var loggers = factory.Services.GetRequiredService<ILoggerFactory>();

        Assert.True(loggers.CreateLogger(AuditLogger.CategoryName).IsEnabled(LogLevel.Information));
        Assert.False(loggers.CreateLogger("Orders.Api").IsEnabled(LogLevel.Warning));
    }

    [Fact]
    public async Task Probes_HaveNoAccessRecord()
    {
        using var factory = new OrdersApiFactory();
        using var client = factory.CreateClient();

        using var live = await client.SendAsync(HttpMethod.Get, "/livez");
        using var ready = await client.SendAsync(HttpMethod.Get, "/readyz");
        using var absent = await client.SendAsync(HttpMethod.Get, "/absent?token=secret");

        var record = Assert.Single(factory.Logs.AccessRecords());
        Assert.Equal("unmatched", record.Field("http_route"));
        Assert.DoesNotContain("secret", JsonSerializer.Serialize(record.Fields), StringComparison.Ordinal);
    }

    private sealed class QuietFactory : OrdersApiFactory
    {
        protected override Dictionary<string, string?> Settings { get; } = new(StringComparer.Ordinal)
        {
            ["Logging:LogLevel:Default"] = "Error",
            ["Logging:LogLevel:Orders"] = "Error",
        };

        // The capturing provider accepts every level, which would hide the filter.
        protected override void ConfigureWebHost(Microsoft.AspNetCore.Hosting.IWebHostBuilder builder)
        {
            base.ConfigureWebHost(builder);
            builder.ConfigureServices(services => services.Remove(
                services.Single(service => ReferenceEquals(service.ImplementationInstance, Logs))));
        }
    }
}
