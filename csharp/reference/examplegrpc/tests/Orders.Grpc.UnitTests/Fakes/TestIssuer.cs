using System.Net;
using System.Security.Cryptography;
using System.Text;

using Microsoft.Extensions.DependencyInjection;
using Microsoft.IdentityModel.JsonWebTokens;
using Microsoft.IdentityModel.Tokens;

using Orders.Grpc.Api.Auth;

namespace Orders.Grpc.UnitTests.Fakes;

/// <summary>
/// An OpenID Connect issuer in memory: it serves the discovery and JWKS
/// documents and mints tokens. The real JwtBearer handler validates them, so
/// the tests need no network and no identity provider.
/// </summary>
public sealed class TestIssuer : IDisposable
{
    public const string Authority = "https://issuer.test";
    public const string Audience = "orders";

    private RSA _rsa = RSA.Create(2048);
    private string _keyId = "test-key-1";
    private string _jwks;
    private int _rotations;

    public TestIssuer()
    {
        _jwks = Jwks();
    }

    /// <summary>False simulates an outage of the identity provider.</summary>
    public bool IsAvailable { get; set; } = true;

    /// <summary>True simulates a provider that accepts the request and never answers.</summary>
    public bool IsHanging { get; set; }

    /// <summary>How often a host asked for the discovery document.</summary>
    public int Fetches { get; private set; }

    /// <summary>The settings that point a host at this issuer.</summary>
    public static IReadOnlyDictionary<string, string?> Settings { get; } =
        new Dictionary<string, string?>(StringComparer.Ordinal)
        {
            ["Auth:Enabled"] = "true",
            ["Auth:Authority"] = Authority,
            ["Auth:Audience"] = Audience,
        };

    /// <summary>Routes the key requests of the host to this issuer.</summary>
    public void Configure(IServiceCollection services)
        => services.AddHttpClient(SigningKeyCache.HttpClientName)
            .ConfigurePrimaryHttpMessageHandler(() => new MetadataHandler(this));

    /// <summary>Signs new tokens with a new key and publishes only that one.</summary>
    public void RotateKey()
    {
        _rsa.Dispose();
        _rsa = RSA.Create(2048);
        _keyId = $"test-key-{++_rotations + 1}";
        _jwks = Jwks();
    }

    public string CreateToken(TokenSpec? spec = null)
    {
        spec ??= new TokenSpec();
        var claims = new Dictionary<string, object>(StringComparer.Ordinal)
        {
            ["aud"] = new[] { spec.Audience },
            ["jti"] = Guid.CreateVersion7().ToString(),
            ["client_id"] = "orders-web",
            ["roles"] = spec.Roles,
        };
        if (spec.Subject is not null)
        {
            claims["sub"] = spec.Subject;
        }

        if (spec.Tenant is not null)
        {
            claims["tenant_id"] = spec.Tenant;
        }

        var now = DateTime.UtcNow;
        var descriptor = new SecurityTokenDescriptor
        {
            Issuer = spec.Issuer,
            TokenType = spec.Type,
            NotBefore = now.AddHours(-1),
            IssuedAt = now.AddHours(-1),
            Expires = now + spec.Lifetime,
            Claims = claims,
            SigningCredentials = Credentials(spec.Algorithm),
        };
        return new JsonWebTokenHandler().CreateToken(descriptor);
    }

    public void Dispose() => _rsa.Dispose();

    private SigningCredentials? Credentials(string algorithm) => algorithm switch
    {
        "none" => null,
        "HS256" => new SigningCredentials(
            new SymmetricSecurityKey(_rsa.ExportSubjectPublicKeyInfo()) { KeyId = _keyId }, algorithm),
        _ => new SigningCredentials(new RsaSecurityKey(_rsa) { KeyId = _keyId }, algorithm),
    };

    private string? Document(string? url) => url switch
    {
        $"{Authority}/.well-known/openid-configuration" =>
            $$"""{"issuer":"{{Authority}}","jwks_uri":"{{Authority}}/jwks"}""",
        $"{Authority}/jwks" => _jwks,
        _ => null,
    };

    // Made with the key, not on request: a host that still fetches must not read a disposed key.
    private string Jwks()
    {
        var key = _rsa.ExportParameters(includePrivateParameters: false);
        string modulus = Base64UrlEncoder.Encode(key.Modulus);
        string exponent = Base64UrlEncoder.Encode(key.Exponent);
        return $$"""{"keys":[{"kty":"RSA","use":"sig","kid":"{{_keyId}}","n":"{{modulus}}","e":"{{exponent}}"}]}""";
    }

    private sealed class MetadataHandler(TestIssuer issuer) : HttpMessageHandler
    {
        protected override async Task<HttpResponseMessage> SendAsync(
            HttpRequestMessage request, CancellationToken cancellationToken)
        {
            ArgumentNullException.ThrowIfNull(request);
            if (request.RequestUri?.AbsolutePath.EndsWith("openid-configuration", StringComparison.Ordinal) is true)
            {
                issuer.Fetches++; // one loop asks
            }

            if (issuer.IsHanging)
            {
                await Task.Delay(Timeout.Infinite, cancellationToken);
            }

            string? body = issuer.IsAvailable ? issuer.Document(request.RequestUri?.AbsoluteUri) : null;
            return body is null
                ? new HttpResponseMessage(HttpStatusCode.ServiceUnavailable)
                : new HttpResponseMessage(HttpStatusCode.OK)
                {
                    Content = new StringContent(body, Encoding.UTF8, "application/json"),
                };
        }
    }
}

/// <summary>A valid access token by default; each test changes one property.</summary>
public sealed record TokenSpec
{
    public string? Subject { get; init; } = "user-1";

    public string? Tenant { get; init; } = "tenant-1";

    public IReadOnlyList<string> Roles { get; init; } = ["orders.reader", "orders.writer"];

    public string Issuer { get; init; } = TestIssuer.Authority;

    public string Audience { get; init; } = TestIssuer.Audience;

    public string Type { get; init; } = "at+jwt";

    public string Algorithm { get; init; } = SecurityAlgorithms.RsaSha256;

    public TimeSpan Lifetime { get; init; } = TimeSpan.FromMinutes(5);
}
