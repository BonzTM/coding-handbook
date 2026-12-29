using Grpc.Core;
using Grpc.Net.Client;

using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.TestHost;
using Microsoft.Extensions.Configuration;
using Microsoft.Extensions.DependencyInjection;

using Orders.Grpc.Api.Auth;
using Orders.Grpc.Api.Grpc;
using Orders.Grpc.Api.Telemetry;
using Orders.Grpc.UnitTests.Fakes;
using Orders.Grpc.UnitTests.Probe.V1;

using Xunit;

namespace Orders.Grpc.UnitTests.Transport;

/// <summary>
/// Maps a service that production code does not know into the production
/// pipeline and calls each of the four call types. The service has no
/// authorization metadata, so only the fallback policy protects it.
/// </summary>
public sealed class CallTypeSecurityTests
{
    public static TheoryData<MethodType> CallTypes() => [.. Enum.GetValues<MethodType>()];

    [Theory]
    [MemberData(nameof(CallTypes))]
    public async Task WithoutToken_IsUnauthenticated(MethodType callType)
    {
        await using var host = await ProbeHost.StartAsync();

        var error = await Assert.ThrowsAsync<RpcException>(() => host.CallAsync(callType, token: null));

        Assert.Equal(StatusCode.Unauthenticated, error.StatusCode);
    }

    [Theory]
    [MemberData(nameof(CallTypes))]
    public async Task WithToken_ReachesTheHandler(MethodType callType)
    {
        await using var host = await ProbeHost.StartAsync();

        await host.CallAsync(callType, host.Issuer.CreateToken());
    }

    [Theory]
    [MemberData(nameof(CallTypes))]
    public async Task UnexpectedException_BecomesGenericInternal(MethodType callType)
    {
        await using var host = await ProbeHost.StartAsync();

        var error = await Assert.ThrowsAsync<RpcException>(
            () => host.CallAsync(callType, host.Issuer.CreateToken(), fail: true));

        Assert.Equal(StatusCode.Internal, error.StatusCode);
        Assert.Equal("internal error", error.Status.Detail);
    }

    private sealed class ProbeHost : IAsyncDisposable
    {
        private readonly WebApplication _app;
        private GrpcChannel? _channel;

        private ProbeHost()
        {
            var builder = WebApplication.CreateBuilder();
            builder.WebHost.UseTestServer();
            builder.Configuration.AddInMemoryCollection(TestIssuer.Settings);
            builder.Services.AddSingleton(TimeProvider.System);
            builder.AddServiceTelemetry();
            builder.AddOrdersSecurity();
            builder.AddOrdersGrpc();
            Issuer.Configure(builder.Services);

            _app = builder.Build();
            _app.UseOrdersGrpcPipeline();
            _app.MapGrpcService<ProbeImplementation>();
        }

        public TestIssuer Issuer { get; } = new();

        public static async Task<ProbeHost> StartAsync()
        {
            var host = new ProbeHost();
            await host._app.StartAsync(TestContext.Current.CancellationToken);
            var server = host._app.GetTestServer();
            host._channel = GrpcChannel.ForAddress(
                server.BaseAddress, new GrpcChannelOptions { HttpHandler = server.CreateHandler() });
            return host;
        }

        public Task CallAsync(MethodType callType, string? token, bool fail = false)
        {
            var headers = new Metadata();
            if (token is not null)
            {
                headers.Add("authorization", $"Bearer {token}");
            }

            var options = new CallOptions(headers, cancellationToken: TestContext.Current.CancellationToken);
            var request = new ProbeRequest { Fail = fail };
            var client = new ProbeService.ProbeServiceClient(_channel!);
            return callType switch
            {
                MethodType.Unary => client.UnaryAsync(request, options).ResponseAsync,
                MethodType.ClientStreaming => ClientStreamAsync(client, request, options),
                MethodType.ServerStreaming => ServerStreamAsync(client, request, options),
                MethodType.DuplexStreaming => DuplexAsync(client, request, options),
                _ => throw new NotSupportedException($"Add a probe for call type {callType}."),
            };
        }

        public async ValueTask DisposeAsync()
        {
            _channel?.Dispose();
            await _app.DisposeAsync();
            Issuer.Dispose();
        }

        private static async Task ClientStreamAsync(
            ProbeService.ProbeServiceClient client, ProbeRequest request, CallOptions options)
        {
            using var call = client.ClientStream(options);
            await SendAsync(call.RequestStream, request);
            await call.ResponseAsync;
        }

        private static async Task ServerStreamAsync(
            ProbeService.ProbeServiceClient client, ProbeRequest request, CallOptions options)
        {
            using var call = client.ServerStream(request, options);
            Assert.True(await call.ResponseStream.MoveNext(options.CancellationToken));
        }

        private static async Task DuplexAsync(
            ProbeService.ProbeServiceClient client, ProbeRequest request, CallOptions options)
        {
            using var call = client.Duplex(options);
            await SendAsync(call.RequestStream, request);
            Assert.True(await call.ResponseStream.MoveNext(options.CancellationToken));
        }

        /// <summary>The server can reject the call before the client finishes writing; the response carries the status.</summary>
        private static async Task SendAsync(IClientStreamWriter<ProbeRequest> stream, ProbeRequest request)
        {
            try
            {
                await stream.WriteAsync(request);
                await stream.CompleteAsync();
            }
            catch (RpcException)
            {
                // Observed again, with the same status, when the caller reads the response.
            }
        }
    }

    public sealed class ProbeImplementation : ProbeService.ProbeServiceBase
    {
        public override Task<ProbeReply> Unary(ProbeRequest request, ServerCallContext context)
            => Task.FromResult(Reply(request));

        public override async Task<ProbeReply> ClientStream(
            IAsyncStreamReader<ProbeRequest> requestStream, ServerCallContext context)
        {
            ArgumentNullException.ThrowIfNull(requestStream);
            ArgumentNullException.ThrowIfNull(context);
            await requestStream.MoveNext(context.CancellationToken);
            return Reply(requestStream.Current);
        }

        public override Task ServerStream(
            ProbeRequest request, IServerStreamWriter<ProbeReply> responseStream, ServerCallContext context)
        {
            ArgumentNullException.ThrowIfNull(responseStream);
            return responseStream.WriteAsync(Reply(request));
        }

        public override async Task Duplex(
            IAsyncStreamReader<ProbeRequest> requestStream,
            IServerStreamWriter<ProbeReply> responseStream,
            ServerCallContext context)
        {
            ArgumentNullException.ThrowIfNull(requestStream);
            ArgumentNullException.ThrowIfNull(responseStream);
            ArgumentNullException.ThrowIfNull(context);
            await requestStream.MoveNext(context.CancellationToken);
            await responseStream.WriteAsync(Reply(requestStream.Current));
        }

        private static ProbeReply Reply(ProbeRequest request)
            => request.Fail ? throw new InvalidOperationException("secret internals") : new ProbeReply();
    }
}
