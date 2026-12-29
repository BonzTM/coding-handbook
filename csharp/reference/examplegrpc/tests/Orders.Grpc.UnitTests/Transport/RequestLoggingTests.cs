using Grpc.Core;

using Orders.Grpc.Api.V1;

using Xunit;

namespace Orders.Grpc.UnitTests.Transport;

/// <summary>The access record and the request ID of an RPC (platform/operations.md, Logs).</summary>
public sealed class RequestLoggingTests : IDisposable
{
    private readonly OrdersGrpcFactory _factory = new();

    [Fact]
    public async Task Call_HasOneAccessRecordAndOneAuditRecord()
    {
        await CreateAsync("caller-42");

        var access = Assert.Single(_factory.Logs.AccessRecords());
        Assert.Equal("/orders.v1.OrdersService/CreateOrder", access.Field("http_route"));
        Assert.Equal("200", access.Field("http_status"));
        Assert.Equal("OK", access.Field("grpc_status"));
        var audit = Assert.Single(_factory.Logs.AuditRecords());
        Assert.Equal(("orders.create", "success"), (audit.Field("action"), audit.Field("result")));
    }

    [Theory]
    [InlineData("caller-42", true)]
    [InlineData("bad id with spaces", false)]
    public async Task RequestId_IsReturned_OrReplaced(string sent, bool kept)
    {
        var headers = await CreateAsync(sent);

        string returned = headers.GetValue("x-request-id")!;
        Assert.Equal(kept, returned == sent);
        Assert.True(kept || Guid.TryParse(returned, out _), returned);
    }

    [Fact]
    public async Task Probes_HaveNoAccessRecord()
    {
        using var client = _factory.CreateClient();
        using var channel = _factory.CreateGrpcChannel();
        var health = new global::Grpc.Health.V1.Health.HealthClient(channel);

        using var live = await client.GetAsync(
            new Uri("/livez", UriKind.Relative), TestContext.Current.CancellationToken);
        await health.CheckAsync(
            new global::Grpc.Health.V1.HealthCheckRequest(), cancellationToken: TestContext.Current.CancellationToken);

        Assert.Empty(_factory.Logs.AccessRecords());
    }

    public void Dispose() => _factory.Dispose();

    private async Task<Metadata> CreateAsync(string requestId)
    {
        using var channel = _factory.CreateGrpcChannel();
        using var call = new OrdersService.OrdersServiceClient(channel).CreateOrderAsync(
            new CreateOrderRequest { ExternalReference = "ord-1", CustomerId = "cust-1", Quantity = 1 },
            new Metadata { { "x-request-id", requestId } },
            cancellationToken: TestContext.Current.CancellationToken);
        await call;
        return await call.ResponseHeadersAsync;
    }
}
