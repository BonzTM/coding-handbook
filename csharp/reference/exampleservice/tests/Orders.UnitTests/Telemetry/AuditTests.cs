using System.Net;

using Orders.UnitTests.Transport;

using Xunit;

namespace Orders.UnitTests.Telemetry;

/// <summary>What the audit stream says about a write (platform/security.md, Audit).</summary>
public sealed class AuditTests : IDisposable
{
    private readonly OrdersApiFactory _factory = new();

    [Fact]
    public async Task Change_NamesTheClientAndTheResource()
    {
        using var client = _factory.CreateClient();

        var order = await client.CreateAsync("ref-audit");

        var record = Assert.Single(_factory.Logs.AuditRecords());
        Assert.Equal(("orders.create", "success"), (record.Field("action"), record.Field("result")));
        Assert.Equal($"/orders/{order.GetProperty("id").GetString()}", record.Field("resource"));
        Assert.False(string.IsNullOrEmpty(record.Field("source")));
    }

    [Fact]
    public async Task WriteThatTheDeadlineCutsOff_IsUnknown()
    {
        using var factory = new ShortDeadlineFactory();
        using var client = factory.CreateClient();
        factory.Repository.BeforeEach = token => Task.Delay(Timeout.Infinite, token);

        using var response = await client.PostOrderAsync(OrdersClient.OrderBody());

        Assert.Equal(HttpStatusCode.GatewayTimeout, response.StatusCode);
        Assert.Equal("unknown", Assert.Single(factory.Logs.AuditRecords()).Field("result"));
    }

    [Fact]
    public async Task DomainFailure_HasNoRecord()
    {
        using var client = _factory.CreateClient();
        await client.CreateAsync("ref-dup");

        using var response = await client.PostOrderAsync(OrdersClient.OrderBody("ref-dup"), key: "other-key");

        Assert.Equal(HttpStatusCode.Conflict, response.StatusCode);
        Assert.Single(_factory.Logs.AuditRecords()); // the first order only
    }

    public void Dispose() => _factory.Dispose();

    private sealed class ShortDeadlineFactory : OrdersApiFactory
    {
        protected override Dictionary<string, string?> Settings { get; } = new(StringComparer.Ordinal)
        {
            ["Server:RequestTimeout"] = "00:00:00.100",
        };
    }
}
