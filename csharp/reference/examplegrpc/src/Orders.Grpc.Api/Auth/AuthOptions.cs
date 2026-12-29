using Microsoft.Extensions.Options;

namespace Orders.Grpc.Api.Auth;

/// <summary>
/// Authentication configuration. Authentication is on by default, in code and
/// in the committed appsettings.json. Only appsettings.Development.json turns
/// it off, and <see cref="AuthOptionsValidator"/> refuses that setting outside
/// Development and Test (platform/security.md, Secure Start).
/// </summary>
internal sealed class AuthOptions
{
    public const string SectionName = "Auth";

    /// <summary>When false, the local-dev scheme authenticates a synthetic principal.</summary>
    public bool Enabled { get; init; } = true;

    /// <summary>OIDC issuer; discovery + JWKS live under it. Also the pinned `iss`.</summary>
    public string Authority { get; init; } = string.Empty;

    /// <summary>
    /// Replaces the discovery document. Only for a container that cannot reach the
    /// issuer under the address in the tokens, for example in docker compose.
    /// </summary>
    public string JwksUrl { get; init; } = string.Empty;

    /// <summary>The pinned `aud`; a token minted for another API must not work here.</summary>
    public string Audience { get; init; } = string.Empty;
}

/// <summary>
/// Runs at startup through ValidateOnStart, before the listener opens. An
/// absent environment name means Production, so the default is the strict case.
/// </summary>
internal sealed class AuthOptionsValidator(IHostEnvironment environment) : IValidateOptions<AuthOptions>
{
    /// <summary>The environments that may turn authentication off, or use an issuer without https.</summary>
    public static bool IsRelaxed(IHostEnvironment environment)
        => environment.IsDevelopment() || environment.IsEnvironment("Test");

    public ValidateOptionsResult Validate(string? name, AuthOptions options)
    {
        ArgumentNullException.ThrowIfNull(options);
        if (!options.Enabled)
        {
            return IsRelaxed(environment)
                ? ValidateOptionsResult.Success
                : ValidateOptionsResult.Fail(
                    $"Auth:Enabled is false in environment '{environment.EnvironmentName}'. Only Development and Test may disable authentication.");
        }

        var failures = new List<string>(capacity: 2);
        if (string.IsNullOrWhiteSpace(options.Authority))
        {
            failures.Add("Auth:Authority is required when Auth:Enabled is true.");
        }

        if (string.IsNullOrWhiteSpace(options.Audience))
        {
            failures.Add("Auth:Audience is required when Auth:Enabled is true.");
        }

        if (!IsRelaxed(environment))
        {
            failures.AddRange(
                from setting in new[] { ("Authority", options.Authority), ("JwksUrl", options.JwksUrl) }
                where setting.Item2.StartsWith("http://", StringComparison.OrdinalIgnoreCase)
                select $"Auth:{setting.Item1} needs https outside Development and Test.");
        }

        return failures.Count == 0
            ? ValidateOptionsResult.Success
            : ValidateOptionsResult.Fail(failures);
    }
}
