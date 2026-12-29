using System.Net;

using Orders.Api.Auth;
using Orders.UnitTests.Fakes;
using Orders.UnitTests.Transport;

using Xunit;

namespace Orders.UnitTests.Lifecycle;

/// <summary>How long the service trusts its signing keys (platform/security.md, User And Service Tokens).</summary>
public sealed class SigningKeyTests : IDisposable
{
    private readonly JwtApiFactory _factory = new();
    private readonly HttpClient _client;

    public SigningKeyTests()
    {
        _client = _factory.CreateClient();
    }

    [Fact]
    public async Task UnknownKey_IsAccepted_AfterARefreshOneMinuteLater()
    {
        Assert.Equal(HttpStatusCode.OK, await ListAsync(_factory.Issuer.CreateToken()));
        _factory.Issuer.RotateKey();
        string token = _factory.Issuer.CreateToken();

        for (int i = 0; i < 20; i++)
        {
            Assert.Equal(HttpStatusCode.Unauthorized, await ListAsync(token));
        }

        Assert.Equal(1, _factory.Issuer.Fetches); // Unknown keys cannot flood the provider.
        await AdvanceUntilAsync(() => _factory.Issuer.Fetches == 2, SigningKeyCache.MinimumInterval);
        await WaitForStatusAsync(HttpStatusCode.OK, () => ListAsync(token));
    }

    /// <summary>In docker compose, the issuer in the token is not reachable from a container.</summary>
    [Fact]
    public async Task JwksUrl_ReplacesDiscovery()
    {
        using var factory = new JwksUrlFactory();
        using var client = factory.CreateClient();

        using var response = await client.SendAsync(HttpMethod.Get, "/orders", token: factory.Issuer.CreateToken());

        Assert.Equal(HttpStatusCode.OK, response.StatusCode);
        Assert.Equal(0, factory.Issuer.Fetches); // Nobody read the discovery document.
    }

    [Fact]
    public async Task WithdrawnKey_StopsWorking_WithoutAnyRequest()
    {
        string token = _factory.Issuer.CreateToken();
        Assert.Equal(HttpStatusCode.OK, await ListAsync(token));
        _factory.Issuer.RotateKey();

        await AdvanceUntilAsync(() => _factory.Issuer.Fetches == 2, TimeSpan.FromMinutes(20));

        await WaitForStatusAsync(HttpStatusCode.Unauthorized, () => ListAsync(token));
    }

    [Fact]
    public async Task HangingProvider_DoesNotDelayAKnownKey()
    {
        string token = _factory.Issuer.CreateToken();
        Assert.Equal(HttpStatusCode.OK, await ListAsync(token));
        _factory.Issuer.IsHanging = true;

        await AdvanceUntilAsync(() => _factory.Issuer.Fetches == 2, TimeSpan.FromMinutes(20));

        Assert.Equal(HttpStatusCode.OK, await ListAsync(token));
    }

    [Fact]
    public async Task OldKeys_StopAfterADay_AndRecover()
    {
        string token = _factory.Issuer.CreateToken();
        Assert.Equal(HttpStatusCode.OK, await ListAsync(token));
        _factory.Issuer.IsAvailable = false;

        _factory.Time.Advance(SigningKeyCache.MaxAge - TimeSpan.FromSeconds(1));
        Assert.Equal(HttpStatusCode.OK, await ListAsync(token));
        _factory.Time.Advance(TimeSpan.FromSeconds(1));

        // The token is good, so 401 would be wrong, and so would an audit record.
        Assert.Equal(HttpStatusCode.ServiceUnavailable, await ListAsync(token));
        Assert.Equal(HttpStatusCode.ServiceUnavailable, await GetAsync("/readyz"));
        Assert.Empty(_factory.Logs.AuditRecords());

        _factory.Issuer.IsAvailable = true;
        int fetches = _factory.Issuer.Fetches;
        await AdvanceUntilAsync(() => _factory.Issuer.Fetches > fetches, SigningKeyCache.MinimumInterval);
        await WaitForStatusAsync(HttpStatusCode.OK, () => ListAsync(token));
    }

    public void Dispose()
    {
        _client.Dispose();
        _factory.Dispose();
    }

    private Task<HttpStatusCode> ListAsync(string token) => GetAsync("/orders", token);

    private async Task<HttpStatusCode> GetAsync(string path, string? token = null)
    {
        using var response = await _client.SendAsync(HttpMethod.Get, path, token: token);
        return response.StatusCode;
    }

    /// <summary>The loop runs on another thread and can set its timer late, so advance again.</summary>
    private async Task AdvanceUntilAsync(Func<bool> condition, TimeSpan step)
    {
        using var limit = Limit();
        while (!condition())
        {
            _factory.Time.Advance(step);
            await Task.Delay(TimeSpan.FromMilliseconds(5), limit.Token);
        }
    }

    private static async Task WaitForStatusAsync(HttpStatusCode expected, Func<Task<HttpStatusCode>> send)
    {
        using var limit = Limit();
        while (await send() != expected)
        {
            await Task.Delay(TimeSpan.FromMilliseconds(5), limit.Token);
        }
    }

    /// <summary>A condition that never comes fails the test after 20 seconds of real time.</summary>
    private static CancellationTokenSource Limit()
    {
        var limit = CancellationTokenSource.CreateLinkedTokenSource(TestContext.Current.CancellationToken);
        limit.CancelAfter(TimeSpan.FromSeconds(20));
        return limit;
    }

    private sealed class JwksUrlFactory : JwtApiFactory
    {
        protected override Dictionary<string, string?> Settings { get; } = new(StringComparer.Ordinal)
        {
            ["Auth:JwksUrl"] = TestIssuer.Authority + "/jwks",
        };
    }
}
