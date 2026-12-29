// Program.cs - the service entrypoint and composition root, adapted from
// csharp/templates/program-main.cs.txt and the keystone exampleservice module.
// It does nothing but wire the process. Startup fails fast (bad config or an
// unloadable TLS key pair aborts before listeners open); shutdown is bounded
// and drains in-flight calls. There is no --migrate mode: this module has no
// database by design (see README).

using Microsoft.AspNetCore.Diagnostics.HealthChecks;
using Microsoft.Extensions.Options;

using Orders.Grpc.Api;
using Orders.Grpc.Api.Auth;
using Orders.Grpc.Api.Grpc;
using Orders.Grpc.Api.Telemetry;
using Orders.Grpc.Api.Tls;
using Orders.Grpc.Core.Orders;

var builder = WebApplication.CreateBuilder(args);

// Configuration precedence (last wins): appsettings.json (committed, no
// secrets) -> appsettings.{Environment}.json -> user secrets (Development) ->
// environment variables -> command line. Section:Key maps to Section__Key in
// the environment (csharp/foundations/configuration.md).

// Options with fail-fast validation: a bad value kills the process at deploy
// time, not on the first call at 3am.
builder.Services.AddOptions<ServerOptions>()
    .BindConfiguration(ServerOptions.SectionName)
    .ValidateDataAnnotations()
    .ValidateOnStart();
builder.Services.AddOptions<TlsOptions>()
    .BindConfiguration(TlsOptions.SectionName)
    .ValidateDataAnnotations()
    .ValidateOnStart();
builder.Services.AddSingleton<IValidateOptions<TlsOptions>, TlsOptionsValidator>();

// Time is an input: one system TimeProvider at the root, injected everywhere,
// FakeTimeProvider in tests (csharp/foundations/time.md).
builder.Services.AddSingleton(TimeProvider.System);

// Telemetry is one extension - structured logging, OTel traces/metrics/logs
// over OTLP, base health-check registration (csharp/operations/observability.md).
builder.AddServiceTelemetry();

// The domain and its in-memory store (this module's honest scope - see
// README; a database-backed service composes an Infrastructure project here
// instead, exactly like the keystone module).
builder.Services.AddSingleton<IOrderStore, InMemoryOrderStore>();
builder.Services.AddSingleton<OrderService>();

// JWT authentication and the deny-by-default fallback policy
// (csharp/operations/security.md).
builder.AddOrdersSecurity();

builder.AddOrdersGrpc();

// grpc.health.v1 over the SAME health-check registrations as /livez//readyz;
// reflection so grpcurl works without local protos (config-gated - internal
// services only).
builder.Services.AddGrpcHealthChecks();
var server = builder.Configuration.GetSection(ServerOptions.SectionName).Get<ServerOptions>() ?? new ServerOptions();
if (server.EnableReflection)
{
    builder.Services.AddGrpcReflection();
}

// Two listeners (gRPC HTTP/2, probes HTTP/1.1) with config-gated TLS/mTLS.
// An unloadable configured key pair throws at bind time and aborts startup -
// never a silent downgrade to plaintext.
var tls = builder.Configuration.GetSection(TlsOptions.SectionName).Get<TlsOptions>() ?? new TlsOptions();
builder.WebHost.ConfigureKestrel(kestrel => kestrel.ConfigureOrdersListeners(server, tls));

// Bounded shutdown: keep the drain budget below the orchestrator's grace
// period (k8s terminationGracePeriodSeconds default 30s). Kestrel drains
// in-flight RPCs; streaming calls observe cancellation and stop.
builder.Services.Configure<HostOptions>(options =>
    options.ShutdownTimeout = TimeSpan.FromSeconds(15));

var app = builder.Build();

if (!tls.HasServerTls)
{
    // Development, Test, or an explicit Tls:AllowPlaintext behind a mesh;
    // TlsOptionsValidator refuses every other case.
    StartupLog.PlaintextListener(app.Logger, server.GrpcPort);
}

app.UseOrdersGrpcPipeline();

// The fallback policy protects every service without its own metadata. Health,
// reflection and the probes opt out, because the kubelet and grpcurl send no
// token.
app.MapGrpcService<OrdersGrpcService>();
app.MapGrpcHealthChecksService().AllowAnonymous();
if (server.EnableReflection)
{
    app.MapGrpcReflectionService().AllowAnonymous();
}

// /livez runs no checks. /readyz runs the "ready"-tagged checks (none in this
// module). See csharp/operations/observability.md.
app.MapHealthChecks("/livez", new HealthCheckOptions { Predicate = _ => false }).AllowAnonymous();
app.MapHealthChecks("/readyz", new HealthCheckOptions
{
    Predicate = registration => registration.Tags.Contains("ready"),
}).AllowAnonymous();

await app.RunAsync();

/// <summary>Source-generated startup log messages (CA1848 - csharp/quality/linting.md).</summary>
internal static partial class StartupLog
{
    [LoggerMessage(Level = LogLevel.Warning,
        Message = "serving PLAINTEXT gRPC on port {GrpcPort}")]
    public static partial void PlaintextListener(ILogger logger, int grpcPort);
}

// Expose the entry point to WebApplicationFactory<Program> in tests
// (top-level statements generate an internal Program otherwise).
// CA1515 wants every type in an application assembly internal; Program is the
// ONE deliberate exception - the xUnit test classes hosting
// WebApplicationFactory<Program> must be public, so their fixture type (and
// therefore Program) must be too.
#pragma warning disable CA1515 // Consider making public types internal
public partial class Program;
#pragma warning restore CA1515
