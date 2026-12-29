using Microsoft.AspNetCore.Authentication;
using Microsoft.AspNetCore.Authentication.JwtBearer;
using Microsoft.AspNetCore.Authorization;
using Microsoft.Extensions.Options;

using Orders.Api.Telemetry;
using Orders.Core.Identity;

namespace Orders.Api.Auth;

/// <summary>
/// Authentication and deny-by-default authorization
/// (csharp/operations/security.md). The fallback policy covers every endpoint.
/// Anonymous access is an explicit opt-in, used only by the probes.
/// </summary>
internal static class OrdersSecurityExtensions
{
    public static WebApplicationBuilder AddOrdersSecurity(this WebApplicationBuilder builder)
    {
        ArgumentNullException.ThrowIfNull(builder);
        var auth = builder.Configuration.GetSection(AuthOptions.SectionName).Get<AuthOptions>()
            ?? new AuthOptions();

        builder.Services.AddSingleton<IValidateOptions<AuthOptions>, AuthOptionsValidator>();
        builder.Services.AddOptions<AuthOptions>()
            .BindConfiguration(AuthOptions.SectionName)
            .ValidateOnStart();

        if (auth.Enabled)
        {
            builder.Services
                .AddAuthentication(JwtBearerDefaults.AuthenticationScheme)
                .AddJwtBearer(options => ConfigureJwt(options, auth));
            AddSigningKeys(builder.Services);
            builder.Services.AddHealthChecks().AddCheck<SigningKeyReadinessCheck>(
                "signing-keys", tags: ["ready"], timeout: TimeSpan.FromSeconds(1));
        }
        else
        {
            builder.Services
                .AddAuthentication(LocalDevAuthenticationHandler.SchemeName)
                .AddScheme<AuthenticationSchemeOptions, LocalDevAuthenticationHandler>(
                    LocalDevAuthenticationHandler.SchemeName, configureOptions: null);
        }

        builder.Services.AddAuthorizationBuilder()
            .SetFallbackPolicy(new AuthorizationPolicyBuilder().RequireAuthenticatedUser().Build())
            .AddPolicy(OrdersPolicies.Read, policy => policy.RequireRole(OrderRoles.Reader))
            .AddPolicy(OrdersPolicies.Write, policy => policy.RequireRole(OrderRoles.Writer));
        builder.Services.AddSingleton<IAuthorizationMiddlewareResultHandler, AuditingAuthorizationResultHandler>();
        return builder;
    }

    private static void AddSigningKeys(IServiceCollection services)
    {
        services.AddHttpClient(SigningKeyCache.HttpClientName, client =>
        {
            client.Timeout = TimeSpan.FromSeconds(10);
            client.MaxResponseContentBufferSize = 1024 * 1024;
        });
        services.AddSingleton<SigningKeyCache>();
        services.AddHostedService(provider => provider.GetRequiredService<SigningKeyCache>());
        services.AddOptions<JwtBearerOptions>(JwtBearerDefaults.AuthenticationScheme)
            .Configure<SigningKeyCache>((options, keys) => options.ConfigurationManager = keys);
        services.AddSingleton<SigningKeyReadinessCheck>();
    }

    /// <summary>The checks of platform/security.md, User And Service Tokens.</summary>
    private static void ConfigureJwt(JwtBearerOptions options, AuthOptions auth)
    {
        options.Authority = auth.Authority;
        options.MapInboundClaims = false;
        options.IncludeErrorDetails = false; // the 401 must not say which check failed
        options.TokenValidationParameters.ValidIssuer = auth.Authority;
        options.TokenValidationParameters.ValidAudience = auth.Audience;
        options.TokenValidationParameters.ValidTypes = ["at+jwt", "application/at+jwt"];
        options.TokenValidationParameters.ValidAlgorithms = ["RS256", "ES256"];
        options.TokenValidationParameters.RequireExpirationTime = true;
        options.TokenValidationParameters.ClockSkew = TimeSpan.FromSeconds(60);
        options.TokenValidationParameters.NameClaimType = CallerClaims.Subject;
        options.TokenValidationParameters.RoleClaimType = CallerClaims.Roles;
        options.Events = new JwtBearerEvents
        {
            OnTokenValidated = context =>
            {
                if (context.Principal is null || !context.Principal.TryGetCaller(out _))
                {
                    context.Fail("The token has no sub or no tenant_id.");
                }

                return Task.CompletedTask;
            },
            OnChallenge = context =>
            {
                context.HttpContext.RequestServices.GetRequiredService<AuditLogger>()
                    .AuthenticationFailed(context.HttpContext);
                return Task.CompletedTask;
            },
        };
    }
}

/// <summary>Policies are named after the capability, not after the role.</summary>
internal static class OrdersPolicies
{
    public const string Read = "orders:read";
    public const string Write = "orders:write";
}
