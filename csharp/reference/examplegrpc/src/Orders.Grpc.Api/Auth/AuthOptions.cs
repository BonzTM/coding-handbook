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

    /// <summary>When false, every call runs as the synthetic local-dev principal.</summary>
    public bool Enabled { get; init; } = true;

    /// <summary>
    /// The single accepted bearer token - the dependency-free reference
    /// authenticator, mirroring the Go reference. Production swaps a JWT/JWKS
    /// validator in behind the same <see cref="IAuthenticator"/> seam (the
    /// keystone exampleservice module shows that wiring end to end).
    /// Supply it via environment (Auth__BearerToken), never in this repo.
    /// </summary>
    public string BearerToken { get; init; } = string.Empty;

    /// <summary>Tenant the static-token principal is scoped to.</summary>
    public string Tenant { get; init; } = "tenant-a";
}

/// <summary>
/// Conditional requirements DataAnnotations cannot express: when auth is
/// enabled, a non-trivial bearer token and a tenant are mandatory. Runs at
/// startup via ValidateOnStart (csharp/foundations/configuration.md).
/// </summary>
internal sealed class AuthOptionsValidator(IHostEnvironment environment) : IValidateOptions<AuthOptions>
{
    private const int MinTokenLength = 16;

    public ValidateOptionsResult Validate(string? name, AuthOptions options)
    {
        ArgumentNullException.ThrowIfNull(options);
        if (!options.Enabled)
        {
            return environment.IsDevelopment() || environment.IsEnvironment("Test")
                ? ValidateOptionsResult.Success
                : ValidateOptionsResult.Fail(
                    $"Auth:Enabled is false in environment '{environment.EnvironmentName}'. Only Development and Test may disable authentication.");
        }

        var failures = new List<string>(capacity: 2);
        if (string.IsNullOrWhiteSpace(options.BearerToken) || options.BearerToken.Length < MinTokenLength)
        {
            failures.Add($"Auth:BearerToken must be at least {MinTokenLength} characters when Auth:Enabled is true.");
        }

        if (string.IsNullOrWhiteSpace(options.Tenant))
        {
            failures.Add("Auth:Tenant is required when Auth:Enabled is true.");
        }

        return failures.Count == 0
            ? ValidateOptionsResult.Success
            : ValidateOptionsResult.Fail(failures);
    }
}
