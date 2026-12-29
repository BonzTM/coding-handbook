// The composition root (csharp/services/grpc-services.md). It wires the process.
// It holds no business rules.

using Microsoft.Extensions.Options;

using Orders.Grpc.Api;
using Orders.Grpc.Api.Auth;
using Orders.Grpc.Api.Grpc;
using Orders.Grpc.Api.Lifecycle;
using Orders.Grpc.Api.Telemetry;
using Orders.Grpc.Api.Tls;
using Orders.Grpc.Core.Orders;

var builder = WebApplication.CreateBuilder(args);

builder.Services.AddSingleton(TimeProvider.System);
builder.AddServiceTelemetry();
builder.AddTrustedProxies();
builder.AddOrdersSecurity();
builder.AddOrdersGrpc();
builder.Services.AddGrpcHealthChecks();
builder.Services.AddGrpcReflection();

// This module has no database (README.md). The store is for one process only.
builder.Services.AddSingleton<IOrderStore, InMemoryOrderStore>();
builder.Services.AddSingleton<OrderService>();

// Invalid settings stop the start.
builder.Services.AddOptions<ServerOptions>()
    .BindConfiguration(ServerOptions.SectionName)
    .ValidateDataAnnotations()
    .ValidateOnStart();
builder.Services.AddSingleton<IValidateOptions<TlsOptions>, TlsOptionsValidator>();
builder.Services.AddOptions<TlsOptions>()
    .BindConfiguration(TlsOptions.SectionName)
    .ValidateDataAnnotations()
    .ValidateOnStart();
var server = builder.Configuration.GetSection(ServerOptions.SectionName).Get<ServerOptions>() ?? new ServerOptions();
var tls = builder.Configuration.GetSection(TlsOptions.SectionName).Get<TlsOptions>() ?? new TlsOptions();
builder.WebHost.ConfigureKestrel(kestrel => kestrel.ConfigureOrdersListeners(server, tls));
builder.AddLifecycle(server);

var app = builder.Build();

app.UseOrdersGrpcPipeline();

// The fallback policy protects every service without its own metadata.
app.MapGrpcService<OrdersGrpcService>();
app.MapGrpcHealthChecksService().AllowAnonymous().DisableHttpMetrics();
if (server.EnableReflection)
{
    app.MapGrpcReflectionService().AllowAnonymous();
}

app.MapProbes();

await app.RunAsync();

// WebApplicationFactory<Program> in the public test classes needs a public type.
#pragma warning disable CA1515 // Consider making public types internal
public partial class Program;
#pragma warning restore CA1515
