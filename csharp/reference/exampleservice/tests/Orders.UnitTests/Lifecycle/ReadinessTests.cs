using System.Net;

using Orders.Api.Auth;
using Orders.UnitTests.Transport;

using Xunit;

namespace Orders.UnitTests.Lifecycle;

/// <summary>Readiness waits for the first signing keys and then ignores an issuer outage.</summary>
public sealed class ReadinessTests
{
    [Fact]
    public async Task SigningKeys_AreRequiredOnce()
    {
        using var factory = new JwtApiFactory();
        factory.Issuer.IsAvailable = false;
        using var client = factory.CreateClient();

        Assert.Equal(HttpStatusCode.ServiceUnavailable, await ProbeAsync(client, "/readyz"));
        Assert.Equal(HttpStatusCode.OK, await ProbeAsync(client, "/livez"));
        factory.Issuer.IsAvailable = true;
        while (await ProbeAsync(client, "/readyz") != HttpStatusCode.OK)
        {
            factory.Time.Advance(SigningKeyCache.StartupInterval);
            await Task.Delay(TimeSpan.FromMilliseconds(5), TestContext.Current.CancellationToken);
        }

        factory.Issuer.IsAvailable = false;
        Assert.Equal(HttpStatusCode.OK, await ProbeAsync(client, "/readyz"));
    }

    private static async Task<HttpStatusCode> ProbeAsync(HttpClient client, string path)
    {
        using var response = await client.SendAsync(HttpMethod.Get, path);
        return response.StatusCode;
    }
}
