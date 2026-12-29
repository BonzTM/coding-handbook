using System.Net;

using Orders.UnitTests.Fakes;

using Xunit;

namespace Orders.UnitTests.Transport;

/// <summary>The token, role and tenant rules of platform/security.md against the real JwtBearer handler.</summary>
public sealed class AuthorizationTests : IDisposable
{
    private readonly JwtApiFactory _factory = new();
    private readonly HttpClient _client;

    public AuthorizationTests()
    {
        _client = _factory.CreateClient();
    }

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
    public async Task InvalidToken_Is401WithoutAReason(string reason, TokenSpec spec)
    {
        using var response = await _client.SendAsync(
            HttpMethod.Get, "/orders", token: _factory.Issuer.CreateToken(spec));

        Assert.True(response.StatusCode == HttpStatusCode.Unauthorized, $"{reason}: {response.StatusCode}");
        Assert.Equal("Bearer", response.Headers.WwwAuthenticate.ToString());
        Assert.Equal("unauthenticated", (await response.ReadJsonAsync()).GetProperty("code").GetString());
    }

    [Fact]
    public async Task TokenFromAnotherKey_Is401()
    {
        using var impostor = new TestIssuer();

        using var response = await _client.SendAsync(HttpMethod.Get, "/orders", token: impostor.CreateToken());

        Assert.Equal(HttpStatusCode.Unauthorized, response.StatusCode);
    }

    [Fact]
    public async Task MissingToken_Is401WithOneAuditAndOneAccessRecord()
    {
        using var response = await _client.SendAsync(HttpMethod.Get, "/orders");

        Assert.Equal(HttpStatusCode.Unauthorized, response.StatusCode);
        Assert.Equal("failure", Assert.Single(_factory.Logs.AuditRecords()).Field("result"));
        var access = Assert.Single(_factory.Logs.AccessRecords());
        Assert.Equal("401", access.Field("http_status"));
        Assert.Equal("/orders", access.Field("http_route"));
    }

    [Fact]
    public async Task ReaderThatCreates_Is403WithOneAuditRecord()
    {
        string token = _factory.Issuer.CreateToken(new TokenSpec { Roles = ["orders.reader"] });

        using var response = await _client.PostOrderAsync(OrdersClient.OrderBody(), token: token);

        Assert.Equal(HttpStatusCode.Forbidden, response.StatusCode);
        Assert.Equal("forbidden", (await response.ReadJsonAsync()).GetProperty("code").GetString());
        var audit = Assert.Single(_factory.Logs.AuditRecords());
        Assert.Equal(("denied", "user-1", "tenant-1"), (audit.Field("result"), audit.Field("actor"), audit.Field("tenant")));
    }

    [Fact]
    public async Task TokenWithoutRoles_CannotRead()
    {
        string token = _factory.Issuer.CreateToken(new TokenSpec { Roles = [] });

        using var response = await _client.SendAsync(HttpMethod.Get, "/orders", token: token);

        Assert.Equal(HttpStatusCode.Forbidden, response.StatusCode);
    }

    [Fact]
    public async Task OrderOfAnotherTenant_Is404()
    {
        using var created = await _client.PostOrderAsync(
            OrdersClient.OrderBody(), token: _factory.Issuer.CreateToken());
        string path = created.Headers.Location!.ToString();
        string stranger = _factory.Issuer.CreateToken(new TokenSpec { Tenant = "tenant-2" });

        using var response = await _client.SendAsync(HttpMethod.Get, path, token: stranger);
        using var owner = await _client.SendAsync(HttpMethod.Get, path, token: _factory.Issuer.CreateToken());

        Assert.Equal(HttpStatusCode.NotFound, response.StatusCode);
        Assert.Equal(HttpStatusCode.OK, owner.StatusCode);
    }

    [Fact]
    public async Task IssuerOutage_DoesNotStopCachedKeys()
    {
        using var before = await _client.SendAsync(HttpMethod.Get, "/orders", token: _factory.Issuer.CreateToken());
        _factory.Issuer.IsAvailable = false;

        using var during = await _client.SendAsync(HttpMethod.Get, "/orders", token: _factory.Issuer.CreateToken());

        Assert.Equal(HttpStatusCode.OK, before.StatusCode);
        Assert.Equal(HttpStatusCode.OK, during.StatusCode);
    }

    [Fact]
    public void TestTokens_MatchThePlatformClaims()
    {
        string payload = _factory.Issuer.CreateToken().Split('.')[1];

        var claims = System.Text.Json.JsonElement.Parse(
            Microsoft.IdentityModel.Tokens.Base64UrlEncoder.Decode(payload));

        FixtureShape.AssertSame(FixtureShape.Load("access-token-claims.json"), claims, "nbf");
    }

    public void Dispose()
    {
        _client.Dispose();
        _factory.Dispose();
    }
}
