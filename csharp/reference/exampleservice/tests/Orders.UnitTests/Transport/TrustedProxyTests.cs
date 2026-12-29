using System.Net;

using Microsoft.Extensions.Options;

using Xunit;

namespace Orders.UnitTests.Transport;

/// <summary>Whose X-Forwarded-For counts (platform/security.md, Audit).</summary>
public sealed class TrustedProxyTests
{
    private const string Client = "203.0.113.7";

    [Theory]
    [InlineData("10.0.0.0/8", "10.1.2.3", Client, Client)]
    [InlineData("10.0.0.0/8", "10.1.2.3", $"198.51.100.9, {Client}, 10.9.9.9", Client)] // The first two hops can lie.
    [InlineData("10.0.0.0/8", "192.0.2.1", Client, "192.0.2.1")]
    [InlineData(null, "10.1.2.3", Client, "10.1.2.3")]
    public async Task AuditSource_IsTheLastUntrustedAddress(
        string? network, string peer, string forwardedFor, string expected)
    {
        using var factory = network is null ? new ProxyFactory() : new ProxyFactory(("TrustedProxies:Networks:0", network));

        await factory.Server.SendAsync(
            context =>
            {
                context.Connection.RemoteIpAddress = IPAddress.Parse(peer);
                context.Request.Path = "/orders";
                context.Request.Headers["X-Forwarded-For"] = forwardedFor;
            },
            TestContext.Current.CancellationToken);

        Assert.Equal(expected, Assert.Single(factory.Logs.AuditRecords()).Field("source"));
    }

    [Theory]
    [InlineData("TrustedProxies:Networks:0", "*")]
    [InlineData("TrustedProxies:Networks:0", "0.0.0.0/0")]
    [InlineData("TrustedProxies:Networks:0", "::/0")]
    [InlineData("ForwardedHeaders_Enabled", "true")]
    public void ListThatTrustsEveryone_FailsStartup(string key, string value)
    {
        using var factory = new ProxyFactory((key, value));

        var error = Assert.Throws<OptionsValidationException>(factory.CreateClient);

        Assert.Contains("TrustedProxies:Networks", error.Message, StringComparison.Ordinal);
    }

    private sealed class ProxyFactory(params (string Key, string? Value)[] settings) : JwtApiFactory
    {
        protected override Dictionary<string, string?> Settings { get; } =
            settings.ToDictionary(entry => entry.Key, entry => entry.Value, StringComparer.Ordinal);
    }
}
