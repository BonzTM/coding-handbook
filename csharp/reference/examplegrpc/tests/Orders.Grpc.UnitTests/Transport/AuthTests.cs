using System.Net;

using Grpc.Core;
using Grpc.Health.V1;

using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.TestHost;

using Orders.Grpc.Api.Auth;
using Orders.Grpc.Api.V1;
using Orders.Grpc.UnitTests.Fakes;

using Xunit;

namespace Orders.Grpc.UnitTests.Transport;

/// <summary>
/// The token rules of platform/security.md against the real JwtBearer handler:
/// each rejected check is UNAUTHENTICATED without a reason, and a valid token
/// without the role is PERMISSION_DENIED from the domain.
/// </summary>
public sealed class AuthTests : IDisposable
{
    private readonly JwtFactory _factory = new();

    public static TheoryData<string, TokenSpec> RejectedTokens() => new()
    {
        { "wrong issuer", new TokenSpec { Issuer = "https://other.test" } },
        { "wrong audience", new TokenSpec { Audience = "billing" } },
        { "ID token type", new TokenSpec { Type = "JWT" } },
        { "no signature", new TokenSpec { Algorithm = "none" } },
        { "algorithm confusion", new TokenSpec { Algorithm = "HS256" } },
        { "algorithm outside the allowlist", new TokenSpec { Algorithm = "RS512" } },
        { "expired", new TokenSpec { Lifetime = TimeSpan.FromMinutes(-5) } },
        { "no tenant", new TokenSpec { Tenant = null } },
        { "empty tenant", new TokenSpec { Tenant = "" } },
        { "no subject", new TokenSpec { Subject = null } },
    };

    [Theory]
    [MemberData(nameof(RejectedTokens))]
    public async Task InvalidToken_IsUnauthenticated(string reason, TokenSpec token)
    {
        ArgumentNullException.ThrowIfNull(token);

        var error = await Assert.ThrowsAsync<RpcException>(
            () => ListAsync(_factory.Issuer.CreateToken(token)));

        Assert.True(error.StatusCode == StatusCode.Unauthenticated, $"{reason}: {error.StatusCode}");
    }

    [Fact]
    public async Task TokenFromAnotherKey_IsUnauthenticated()
    {
        using var impostor = new TestIssuer();

        var error = await Assert.ThrowsAsync<RpcException>(() => ListAsync(impostor.CreateToken()));

        Assert.Equal(StatusCode.Unauthenticated, error.StatusCode);
    }

    [Fact]
    public async Task RejectedCall_HasAnAccessRecord()
    {
        await Assert.ThrowsAsync<RpcException>(() => ListAsync(token: null));

        Assert.Equal("Unauthenticated", Assert.Single(_factory.Logs.AccessRecords()).Field("grpc_status"));
        Assert.Equal("failure", Assert.Single(_factory.Logs.AuditRecords()).Field("result"));
    }

    [Fact]
    public async Task ValidToken_Succeeds_AndSurvivesAnIssuerOutage()
    {
        await ListAsync(_factory.Issuer.CreateToken());
        _factory.Issuer.IsAvailable = false;

        await ListAsync(_factory.Issuer.CreateToken());
    }

    /// <summary>The token is good, so UNAUTHENTICATED would be wrong.</summary>
    [Fact]
    public async Task KeysOlderThanADay_AreUnavailable()
    {
        string token = _factory.Issuer.CreateToken();
        await ListAsync(token);
        _factory.Issuer.IsAvailable = false;
        _factory.Time.Advance(SigningKeyCache.MaxAge);

        var error = await Assert.ThrowsAsync<RpcException>(() => ListAsync(token));

        Assert.Equal(StatusCode.Unavailable, error.StatusCode);
        Assert.Equal("Unavailable", _factory.Logs.AccessRecords()[^1].Field("grpc_status"));
        Assert.Empty(_factory.Logs.AuditRecords());
    }

    /// <summary>A client that balances the load asks gRPC health, and the platform asks /readyz.</summary>
    [Fact]
    public async Task HealthService_AgreesWithReadyz_WithoutKeysAndWithThem()
    {
        await using var keyless = new JwtFactory();
        keyless.Issuer.IsAvailable = false;

        var before = await ProbeBothAsync(keyless);
        await ListAsync(_factory.Issuer.CreateToken()); // It waits for the first signing keys.
        var after = await ProbeBothAsync(_factory);

        Assert.Equal((HttpStatusCode.ServiceUnavailable, HealthCheckResponse.Types.ServingStatus.NotServing), before);
        Assert.Equal((HttpStatusCode.OK, HealthCheckResponse.Types.ServingStatus.Serving), after);
    }

    [Theory]
    [InlineData("10.1.2.3", "203.0.113.7")]
    [InlineData("192.0.2.1", "192.0.2.1")]
    public async Task AuditSource_TrustsOnlyTheConfiguredProxies(string peer, string expected)
    {
        await using var factory = new JwtFactory(("TrustedProxies:Networks:0", "10.0.0.0/8"));

        await factory.Server.SendAsync(
            context =>
            {
                context.Connection.RemoteIpAddress = IPAddress.Parse(peer);
                context.Request.Path = "/orders.v1.OrdersService/ListOrders";
                context.Request.Headers["X-Forwarded-For"] = "203.0.113.7";
            },
            TestContext.Current.CancellationToken);

        Assert.Equal(expected, Assert.Single(factory.Logs.AuditRecords()).Field("source"));
    }

    [Fact]
    public async Task TokenWithoutWriterRole_CreateIsPermissionDenied()
    {
        using var channel = _factory.CreateGrpcChannel();
        var client = new OrdersService.OrdersServiceClient(channel);
        string token = _factory.Issuer.CreateToken(new TokenSpec { Roles = ["orders.reader"] });

        var error = await Assert.ThrowsAsync<RpcException>(async () => await client.CreateOrderAsync(
            new CreateOrderRequest { ExternalReference = "ord-1", CustomerId = "cust-1", Quantity = 1 },
            Bearer(token),
            cancellationToken: TestContext.Current.CancellationToken));

        Assert.Equal(StatusCode.PermissionDenied, error.StatusCode);
        Assert.Equal("denied", Assert.Single(_factory.Logs.AuditRecords()).Field("result"));
    }

    [Fact]
    public async Task HealthService_NeedsNoToken()
    {
        await ListAsync(_factory.Issuer.CreateToken()); // It waits for the first signing keys.
        using var channel = _factory.CreateGrpcChannel();
        var health = new Health.HealthClient(channel);

        var response = await health.CheckAsync(
            new HealthCheckRequest(), cancellationToken: TestContext.Current.CancellationToken);

        Assert.Equal(HealthCheckResponse.Types.ServingStatus.Serving, response.Status);
    }

    public void Dispose() => _factory.Dispose();

    private static async Task<(HttpStatusCode Http, HealthCheckResponse.Types.ServingStatus Grpc)> ProbeBothAsync(
        JwtFactory factory)
    {
        var token = TestContext.Current.CancellationToken;
        using var http = factory.CreateClient();
        using var channel = factory.CreateGrpcChannel();
        using var ready = await http.GetAsync(new Uri("/readyz", UriKind.Relative), token);
        var health = await new Health.HealthClient(channel).CheckAsync(
            new HealthCheckRequest(), cancellationToken: token);
        return (ready.StatusCode, health.Status);
    }

    private async Task ListAsync(string? token)
    {
        using var channel = _factory.CreateGrpcChannel();
        var client = new OrdersService.OrdersServiceClient(channel);
        await client.ListOrdersAsync(
            new ListOrdersRequest(),
            token is null ? [] : Bearer(token),
            cancellationToken: TestContext.Current.CancellationToken);
    }

    private static Metadata Bearer(string token) => new() { { "authorization", $"Bearer {token}" } };

    private sealed class JwtFactory(params (string Key, string? Value)[] settings) : OrdersGrpcFactory
    {
        public TestIssuer Issuer { get; } = new();

        protected override void ConfigureWebHost(IWebHostBuilder builder)
        {
            base.ConfigureWebHost(builder);
            foreach (var (key, value) in TestIssuer.Settings)
            {
                builder.UseSetting(key, value);
            }

            foreach (var (key, value) in settings)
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
}
