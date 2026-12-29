using Microsoft.AspNetCore.HttpOverrides;
using Microsoft.Extensions.Options;

using IPNetwork = System.Net.IPNetwork;

namespace Orders.Grpc.Api;

/// <summary>
/// The networks whose X-Forwarded-For and X-Forwarded-Proto count
/// (platform/security.md, Audit). Empty means that the peer is the client.
/// </summary>
internal sealed class TrustedProxyOptions
{
    public const string SectionName = "TrustedProxies";

    public IReadOnlyList<string> Networks { get; init; } = [];
}

/// <summary>Stops the start for a list that trusts everyone: each caller could then choose its address.</summary>
internal sealed class TrustedProxyOptionsValidator(IConfiguration configuration) : IValidateOptions<TrustedProxyOptions>
{
    public ValidateOptionsResult Validate(string? name, TrustedProxyOptions options)
    {
        ArgumentNullException.ThrowIfNull(options);
        // ASPNETCORE_FORWARDEDHEADERS_ENABLED adds the middleware without any list.
        if (configuration.GetValue<bool>("ForwardedHeaders_Enabled"))
        {
            return ValidateOptionsResult.Fail(
                "ASPNETCORE_FORWARDEDHEADERS_ENABLED trusts every peer. Set TrustedProxies:Networks instead.");
        }

        string? invalid = options.Networks.FirstOrDefault(
            text => !IPNetwork.TryParse(text, out var network) || network.PrefixLength == 0);
        return invalid is null
            ? ValidateOptionsResult.Success
            : ValidateOptionsResult.Fail(
                $"TrustedProxies:Networks has '{invalid}'. Use networks such as 10.0.0.0/8, never all addresses.");
    }
}

internal static class TrustedProxyExtensions
{
    public static WebApplicationBuilder AddTrustedProxies(this WebApplicationBuilder builder)
    {
        ArgumentNullException.ThrowIfNull(builder);
        builder.Services.AddSingleton<IValidateOptions<TrustedProxyOptions>, TrustedProxyOptionsValidator>();
        builder.Services.AddOptions<TrustedProxyOptions>()
            .BindConfiguration(TrustedProxyOptions.SectionName)
            .ValidateOnStart();
        return builder;
    }

    /// <summary>
    /// The first middleware, so that all others see the client address. With an
    /// empty list it adds nothing, because the framework reads "no known
    /// proxies" as "trust every peer".
    /// </summary>
    public static WebApplication UseTrustedProxies(this WebApplication app)
    {
        ArgumentNullException.ThrowIfNull(app);
        var networks = app.Services.GetRequiredService<IOptions<TrustedProxyOptions>>().Value.Networks;
        if (networks.Count == 0)
        {
            return app;
        }

        var options = new ForwardedHeadersOptions
        {
            ForwardedHeaders = ForwardedHeaders.XForwardedFor | ForwardedHeaders.XForwardedProto,
            ForwardLimit = null, // walk back through all trusted proxies, and stop at the first other address
        };
        options.KnownProxies.Clear();
        options.KnownIPNetworks.Clear();
        foreach (string network in networks)
        {
            options.KnownIPNetworks.Add(IPNetwork.Parse(network));
        }

        app.UseForwardedHeaders(options);
        return app;
    }
}
