// The composition root, and the only file in the API that touches
// Infrastructure (csharp/foundations/project-setup.md). It wires the process.
// It holds no business rules.

using Microsoft.AspNetCore.Http.Timeouts;

using Orders.Api;
using Orders.Api.Auth;
using Orders.Api.Contracts;
using Orders.Api.Endpoints;
using Orders.Api.Errors;
using Orders.Api.Lifecycle;
using Orders.Api.Middleware;
using Orders.Api.OpenApi;
using Orders.Api.RateLimiting;
using Orders.Api.Telemetry;
using Orders.Infrastructure;

var builder = WebApplication.CreateBuilder(args);

builder.Services.AddSingleton(TimeProvider.System);
builder.AddServiceTelemetry();
builder.AddTrustedProxies();
builder.AddOrdersSecurity();
builder.AddOrdersRateLimiting();
builder.Services.AddOrdersInfrastructure(builder.Configuration);

// Request limits and shutdown budgets. Invalid settings stop the start.
builder.Services.AddOptions<HttpServerOptions>()
    .BindConfiguration(HttpServerOptions.SectionName)
    .ValidateDataAnnotations()
    .ValidateOnStart();
var server = builder.Configuration.GetSection(HttpServerOptions.SectionName).Get<HttpServerOptions>()
    ?? new HttpServerOptions();
builder.WebHost.ConfigureKestrel(kestrel =>
{
    kestrel.AddServerHeader = false;
    kestrel.Limits.MaxRequestBodySize = server.MaxRequestBodyBytes;
    kestrel.Limits.KeepAliveTimeout = server.KeepAliveTimeout;
});
builder.Services.AddRequestTimeouts(options =>
    options.DefaultPolicy = new RequestTimeoutPolicy { Timeout = server.RequestTimeout });
builder.AddLifecycle(server);

// One error format for every failure. ThrowOnBadRequest sends binding failures to
// the exception handler, because the framework's own answer names CLR types.
builder.Services.AddSingleton<IProblemDetailsWriter, ProblemWriter>();
builder.Services.AddProblemDetails();
builder.Services.AddExceptionHandler<ProblemExceptionHandler>();
builder.Services.Configure<RouteHandlerOptions>(options => options.ThrowOnBadRequest = true);

builder.Services.AddValidation();
builder.Services.ConfigureHttpJsonOptions(options => OrdersJsonContext.Apply(options.SerializerOptions));
builder.Services.AddOrdersOpenApi();

var app = builder.Build();

// The order is a contract (platform/http-contract.md, Middleware Order). Kestrel
// applies the body limit when a component reads the body.
app.UseTrustedProxies();
app.UseMiddleware<RequestIdMiddleware>();
app.UseMiddleware<SecurityHeadersMiddleware>();
app.UseMiddleware<AccessLogMiddleware>();
app.UseExceptionHandler();
app.UseStatusCodePages();
app.UseRouting();
app.UseMiddleware<ConcurrencyLimitMiddleware>();
app.UseRequestTimeouts();
app.UseAuthentication();
app.UseRateLimiter();
app.UseAuthorization();

app.MapProbes();
app.MapOrderEndpoints();
if (app.Environment.IsDevelopment())
{
    app.MapOpenApi().AllowAnonymous();
}

// `--migrate` applies the migrations and exits. A normal start never changes the
// schema (csharp/services/database.md).
if (args.Contains("--migrate", StringComparer.Ordinal))
{
    await app.MigrateOrdersDatabaseAsync();
    return;
}

await app.RunAsync();

// WebApplicationFactory<Program> in the public test classes needs a public type.
#pragma warning disable CA1515 // Consider making public types internal
public partial class Program;
#pragma warning restore CA1515
