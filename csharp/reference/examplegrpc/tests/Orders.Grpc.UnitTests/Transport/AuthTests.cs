using Grpc.Core;
using Grpc.Health.V1;

using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.TestHost;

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
        using var channel = _factory.CreateGrpcChannel();
        var health = new Health.HealthClient(channel);

        var response = await health.CheckAsync(
            new HealthCheckRequest(), cancellationToken: TestContext.Current.CancellationToken);

        Assert.Equal(HealthCheckResponse.Types.ServingStatus.Serving, response.Status);
    }

    public void Dispose() => _factory.Dispose();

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

    private sealed class JwtFactory : OrdersGrpcFactory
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
            if (disposing)
            {
                Issuer.Dispose();
            }

            base.Dispose(disposing);
        }
    }
}
