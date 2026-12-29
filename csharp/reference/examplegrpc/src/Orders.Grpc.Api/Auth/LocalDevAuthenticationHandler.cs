using System.Security.Claims;
using System.Text.Encodings.Web;

using Microsoft.AspNetCore.Authentication;
using Microsoft.Extensions.Options;

using Orders.Grpc.Core.Identity;

namespace Orders.Grpc.Api.Auth;

/// <summary>
/// Authenticates every request as one synthetic principal, so the service runs
/// without an identity provider. Registered only when `Auth:Enabled` is false,
/// which <see cref="AuthOptionsValidator"/> allows in Development and Test.
/// </summary>
internal sealed class LocalDevAuthenticationHandler(
    IOptionsMonitor<AuthenticationSchemeOptions> options,
    ILoggerFactory logger,
    UrlEncoder encoder) : AuthenticationHandler<AuthenticationSchemeOptions>(options, logger, encoder)
{
    public const string SchemeName = "LocalDev";

    protected override Task<AuthenticateResult> HandleAuthenticateAsync()
    {
        var identity = new ClaimsIdentity(
            [
                new Claim(CallerClaims.Subject, "local-dev"),
                new Claim(CallerClaims.Tenant, "local-dev"),
                new Claim(CallerClaims.Roles, OrderRoles.Reader),
                new Claim(CallerClaims.Roles, OrderRoles.Writer),
            ],
            authenticationType: SchemeName,
            nameType: CallerClaims.Subject,
            roleType: CallerClaims.Roles);
        var ticket = new AuthenticationTicket(new ClaimsPrincipal(identity), SchemeName);
        return Task.FromResult(AuthenticateResult.Success(ticket));
    }
}
