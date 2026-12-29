using Grpc.AspNetCore.Server;

using Microsoft.Extensions.Options;

using Orders.Grpc.Api.Auth;
using Orders.Grpc.Api.Grpc.Interceptors;
using Orders.Grpc.Api.Middleware;

namespace Orders.Grpc.Api.Grpc;

/// <summary>
/// The gRPC layer and the middleware around it. Program.cs and
/// CallTypeSecurityTests use the same two methods, so the test proves the
/// production pipeline for a service that does not exist yet.
/// </summary>
internal static class OrdersGrpcExtensions
{
    public static WebApplicationBuilder AddOrdersGrpc(this WebApplicationBuilder builder)
    {
        ArgumentNullException.ThrowIfNull(builder);
        builder.Services.AddGrpc(options => options.Interceptors.Add<ExceptionMappingInterceptor>());
        builder.Services.AddOptions<GrpcServiceOptions>().Configure<IOptions<ServerOptions>>(
            (grpc, server) => grpc.MaxReceiveMessageSize = server.Value.MaxMessageBytes);
        return builder;
    }

    /// <summary>
    /// Authentication and the access log are middleware, not interceptors. They
    /// must also cover calls that never reach the gRPC layer
    /// (csharp/services/grpc-services.md).
    /// </summary>
    public static WebApplication UseOrdersGrpcPipeline(this WebApplication app)
    {
        ArgumentNullException.ThrowIfNull(app);
        app.UseTrustedProxies();
        app.UseMiddleware<RequestIdMiddleware>();
        app.UseMiddleware<RpcAccessLogMiddleware>();
        app.UseMiddleware<ConcurrencyLimitMiddleware>();
        app.Use(AnswerUnavailableWithoutKeysAsync);
        app.UseAuthentication();
        app.UseAuthorization();
        return app;
    }

    /// <summary>A gRPC client reads HTTP 503 as UNAVAILABLE, so it retries later and keeps its token.</summary>
    private static async Task AnswerUnavailableWithoutKeysAsync(HttpContext context, RequestDelegate next)
    {
        try
        {
            await next(context).ConfigureAwait(false);
        }
        catch (SigningKeysUnavailableException)
        {
            context.Response.StatusCode = StatusCodes.Status503ServiceUnavailable; // the JwtBearer handler logged it
        }
    }
}
