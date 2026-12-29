using System.Net;

using Grpc.Core;
using Grpc.Health.V1;

using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.Hosting.Server;
using Microsoft.AspNetCore.Hosting.Server.Features;
using Microsoft.AspNetCore.Http.Features;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Logging;

using Orders.Grpc.Api;
using Orders.Grpc.Api.Tls;
using Orders.Grpc.Api.V1;
using Orders.Grpc.UnitTests.Fakes;

using Xunit;

namespace Orders.Grpc.UnitTests.Transport;

/// <summary>The limits of the server for calls, connections and time (platform/operations.md, gRPC).</summary>
public sealed class LimitTests
{
    [Fact]
    public async Task CallOverTheLimit_IsResourceExhausted_AndHealthStillAnswers()
    {
        var token = TestContext.Current.CancellationToken;
        var store = new WaitingOrderStore();
        using var factory = new OneCallFactory(store);
        using var channel = factory.CreateGrpcChannel();
        var orders = new OrdersService.OrdersServiceClient(channel);
        var health = new Health.HealthClient(channel);
        using var first = orders.ListOrdersAsync(new ListOrdersRequest(), cancellationToken: token);
        await store.Entered.WaitAsync(token);

        var refused = await Assert.ThrowsAsync<RpcException>(
            async () => await orders.ListOrdersAsync(
                new ListOrdersRequest(), deadline: DateTime.UtcNow.AddSeconds(5), cancellationToken: token));
        var probe = await health.CheckAsync(new HealthCheckRequest(), cancellationToken: token);
        store.Release();
        await first;
        await orders.ListOrdersAsync(new ListOrdersRequest(), cancellationToken: token);

        Assert.Equal(StatusCode.ResourceExhausted, refused.StatusCode);
        Assert.Equal(HealthCheckResponse.Types.ServingStatus.Serving, probe.Status);
        Assert.Contains(factory.Logs.AccessRecords(), record => record.Field("grpc_status") == "ResourceExhausted");
    }

    /// <summary>The client sends no deadline, or one that is longer than the limit.</summary>
    [Theory]
    [InlineData(null)]
    [InlineData(300)]
    public async Task CallOverTheServerLimit_IsDeadlineExceeded(int? clientSeconds)
    {
        var token = TestContext.Current.CancellationToken;
        var store = new WaitingOrderStore();
        using var factory = new OrdersGrpcFactory(store);
        using var channel = factory.CreateGrpcChannel();
        DateTime? deadline = clientSeconds is { } seconds ? DateTime.UtcNow.AddSeconds(seconds) : null;
        using var call = new OrdersService.OrdersServiceClient(channel).ListOrdersAsync(
            new ListOrdersRequest(), deadline: deadline, cancellationToken: token);
        await store.Entered.WaitAsync(token);

        factory.Time.Advance(new ServerOptions().MaxRpcDuration);

        var error = await Assert.ThrowsAsync<RpcException>(async () => await call);
        Assert.Equal(StatusCode.DeadlineExceeded, error.StatusCode);
    }

    /// <summary>A full gRPC port must not make the probes fail, or the platform restarts a busy instance.</summary>
    [Fact]
    public async Task ConnectionOverTheLimit_IsRefused_AndTheProbesStillAnswer()
    {
        var token = TestContext.Current.CancellationToken;
        var builder = WebApplication.CreateSlimBuilder();
        builder.Logging.ClearProviders();
        builder.WebHost.ConfigureKestrel(kestrel => kestrel.ConfigureOrdersListeners(
            new ServerOptions { GrpcPort = 0, ProbesPort = 0, MaxConnections = 1 }, new TlsOptions()));
        await using var app = builder.Build();
        app.MapGet("/", () => "ok");
        await app.StartAsync(token);
        int[] ports = [.. app.Services.GetRequiredService<IServer>().Features
            .GetRequiredFeature<IServerAddressesFeature>().Addresses.Select(address => new Uri(address).Port)];
        using var first = CreateClient(ports[0], HttpVersion.Version20);
        using var second = CreateClient(ports[0], HttpVersion.Version20);
        using var probe = CreateClient(ports[1], HttpVersion.Version11);

        Assert.Equal("ok", await first.GetStringAsync(new Uri("/", UriKind.Relative), token));
        await Assert.ThrowsAsync<HttpRequestException>(
            () => second.GetStringAsync(new Uri("/", UriKind.Relative), token));
        Assert.Equal("ok", await probe.GetStringAsync(new Uri("/", UriKind.Relative), token));
    }

    private static HttpClient CreateClient(int port, Version version) => new()
    {
        BaseAddress = new Uri($"http://127.0.0.1:{port}"),
        DefaultRequestVersion = version,
        DefaultVersionPolicy = HttpVersionPolicy.RequestVersionExact,
    };

    private sealed class OneCallFactory(WaitingOrderStore store) : OrdersGrpcFactory(store)
    {
        protected override Dictionary<string, string?> Settings { get; } = new(StringComparer.Ordinal)
        {
            ["Server:MaxConcurrentCalls"] = "1",
        };
    }
}
