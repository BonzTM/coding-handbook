using System.Globalization;
using System.Threading.RateLimiting;

using Orders.Api.Auth;

namespace Orders.Api.RateLimiting;

/// <summary>
/// One token bucket for each tenant and subject, or for each client address when
/// the caller is anonymous. A rejection is 429 with Retry-After. The framework's
/// default is 503 without the header.
/// </summary>
internal static class OrdersRateLimitingExtensions
{
    public const string PerClientPolicy = "per-client";

    public static WebApplicationBuilder AddOrdersRateLimiting(this WebApplicationBuilder builder)
    {
        var limits = builder.Configuration.GetSection(RateLimitingOptions.SectionName).Get<RateLimitingOptions>()
            ?? new RateLimitingOptions();

        builder.Services.AddOptions<RateLimitingOptions>()
            .BindConfiguration(RateLimitingOptions.SectionName)
            .ValidateDataAnnotations()
            .ValidateOnStart();

        builder.Services.AddRateLimiter(options =>
        {
            options.RejectionStatusCode = StatusCodes.Status429TooManyRequests;
            options.OnRejected = (context, _) =>
            {
                var retryAfter = context.Lease.TryGetMetadata(MetadataName.RetryAfter, out var fromLease)
                    ? fromLease
                    : limits.ReplenishmentPeriod;
                context.HttpContext.Response.Headers.RetryAfter =
                    Math.Max(1, (int)retryAfter.TotalSeconds).ToString(CultureInfo.InvariantCulture);
                return ValueTask.CompletedTask;
            };
            options.AddPolicy(PerClientPolicy, context =>
                RateLimitPartition.GetTokenBucketLimiter(
                    PartitionKey(context),
                    _ => new TokenBucketRateLimiterOptions
                    {
                        TokenLimit = limits.TokenLimit,
                        TokensPerPeriod = limits.TokensPerPeriod,
                        ReplenishmentPeriod = limits.ReplenishmentPeriod,
                        QueueLimit = 0,
                    }));
        });

        return builder;
    }

    private static string PartitionKey(HttpContext context)
        => context.User.TryGetCaller(out var caller)
            ? $"{caller!.Tenant.Value}\n{caller.Subject}"
            : context.Connection.RemoteIpAddress?.ToString() ?? "anonymous";
}
