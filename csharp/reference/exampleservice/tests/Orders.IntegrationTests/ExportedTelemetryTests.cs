using System.Collections.Concurrent;
using System.Text;

using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.Http;
using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Logging;

using Npgsql;

using Orders.Api.Telemetry;
using Orders.Infrastructure.Data;

using Xunit;

namespace Orders.IntegrationTests;

/// <summary>
/// PostgreSQL quotes the value that it refuses. This test reads the bytes that the
/// real wiring sends to a collector (platform/operations.md, Verification). A
/// sanitizer that runs after the exporter would change nothing, and only this test
/// would show it.
/// </summary>
public sealed partial class ExportedTelemetryTests(PostgresFixture fixture)
{
    private const string Marker = "marked-value";

    private static CancellationToken Token => TestContext.Current.CancellationToken;

    [Fact]
    public async Task RefusedValue_IsInNoLogAndNoSpan()
    {
        var bodies = new ConcurrentDictionary<string, string>(StringComparer.Ordinal);
        await using var collector = CreateCollector(bodies);
        await collector.StartAsync(Token);

        await FailOnceAsync(collector.Urls.Single());

        Assert.Contains("SQLSTATE 22007", bodies["logs"], StringComparison.Ordinal);
        Assert.Contains("SQLSTATE 22007", bodies["traces"], StringComparison.Ordinal);
        Assert.All(bodies.Values, body => Assert.DoesNotContain(Marker, body, StringComparison.Ordinal));
    }

    /// <summary>Stopping the host flushes the exporters.</summary>
    private async Task FailOnceAsync(string endpoint)
    {
        var builder = WebApplication.CreateSlimBuilder();
        builder.WebHost.UseUrls("http://127.0.0.1:0");
        builder.Logging.SetMinimumLevel(LogLevel.Trace);
        builder.Configuration["OTEL_EXPORTER_OTLP_ENDPOINT"] = endpoint;
        builder.Configuration["OTEL_EXPORTER_OTLP_PROTOCOL"] = "http/protobuf";
        builder.Services.AddSingleton(TimeProvider.System);
        builder.Services.AddDbContext<OrdersDbContext>(options => options.UseOrdersDatabase(fixture.ConnectionString));
        builder.AddServiceTelemetry();
        await using var app = builder.Build();
        await app.StartAsync(Token);
        await using (var scope = app.Services.CreateAsyncScope())
        {
            var db = scope.ServiceProvider.GetRequiredService<OrdersDbContext>();
            var error = await Assert.ThrowsAsync<PostgresException>(() => db.Database
                .SqlQuery<DateTime>($"""SELECT CAST({Marker} AS date) AS "Value" """)
                .SingleAsync(Token));
            Assert.Contains(Marker, error.Message, StringComparison.Ordinal); // Otherwise the test proves nothing.
            LogFailed(app.Services.GetRequiredService<ILogger<ExportedTelemetryTests>>(), error);
        }

        await app.StopAsync(Token);
    }

    private static WebApplication CreateCollector(ConcurrentDictionary<string, string> bodies)
    {
        var builder = WebApplication.CreateSlimBuilder();
        builder.Logging.ClearProviders();
        builder.WebHost.UseUrls("http://127.0.0.1:0");
        var app = builder.Build();
        app.MapPost("/v1/{signal}", async (string signal, HttpRequest request) =>
        {
            using var body = new MemoryStream();
            await request.Body.CopyToAsync(body, Token);
            string text = Encoding.Latin1.GetString(body.ToArray());
            bodies.AddOrUpdate(signal, text, (_, earlier) => earlier + text);
            return Results.Ok();
        });
        return app;
    }

    [LoggerMessage(Level = LogLevel.Error, Message = "failed")]
    private static partial void LogFailed(ILogger logger, Exception exception);
}
