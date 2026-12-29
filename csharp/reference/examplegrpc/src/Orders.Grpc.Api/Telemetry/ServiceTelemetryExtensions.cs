using Microsoft.Extensions.Logging.Console;

using OpenTelemetry;
using OpenTelemetry.Exporter;
using OpenTelemetry.Metrics;
using OpenTelemetry.Resources;
using OpenTelemetry.Trace;

namespace Orders.Grpc.Api.Telemetry;

/// <summary>
/// All log, trace and metric wiring. Program.cs calls it once
/// (csharp/operations/observability.md).
/// </summary>
internal static class ServiceTelemetryExtensions
{
    /// <summary>Three exporters flush one after the other inside the five-second budget.</summary>
    private const int ExportTimeoutMilliseconds = 1_500;

    public static WebApplicationBuilder AddServiceTelemetry(this WebApplicationBuilder builder)
    {
        ArgumentNullException.ThrowIfNull(builder);
        var identity = ServiceIdentity.From(builder.Configuration, builder.Environment);
        builder.Services.AddSingleton(identity);
        AddLogging(builder.Logging);
        AddOpenTelemetry(builder, identity);
        builder.Services.AddSingleton<OrdersGrpcMetrics>();
        return builder;
    }

    private static void AddLogging(ILoggingBuilder logging)
    {
        logging.ClearProviders();
        logging.AddConsole(options => options.FormatterName = PlatformLogFormatter.FormatterName);
        logging.AddConsoleFormatter<PlatformLogFormatter, ConsoleFormatterOptions>();
        // A rule for this exact category wins over Logging:LogLevel:Default, so
        // the application log level cannot silence the audit records.
        logging.AddFilter(AuditLogger.CategoryName, LogLevel.Information);
        logging.Services.AddSingleton<AuditLogger>();
    }

    private static void AddOpenTelemetry(WebApplicationBuilder builder, ServiceIdentity identity)
    {
        var telemetry = builder.Services.AddOpenTelemetry()
            .ConfigureResource(resource => resource.AddService(identity.Name, serviceVersion: identity.Version))
            .WithTracing(tracing => tracing
                .AddProcessor(new SpanSanitizer())
                .AddSource(OrdersGrpcTelemetry.ActivitySourceName)
                .AddAspNetCoreInstrumentation()) // includes gRPC server spans
            .WithMetrics(metrics => metrics
                .AddMeter(OrdersGrpcMetrics.MeterName)
                .AddAspNetCoreInstrumentation()
                .AddRuntimeInstrumentation())
            .WithLogging(configureBuilder: null, options => options.AddProcessor(new LogSanitizer()));

        // Without an endpoint, export nothing. The SDK would use localhost.
        if (!string.IsNullOrWhiteSpace(builder.Configuration["OTEL_EXPORTER_OTLP_ENDPOINT"]))
        {
            builder.Services.Configure<OtlpExporterOptions>(
                options => options.TimeoutMilliseconds = ExportTimeoutMilliseconds);
            telemetry.UseOtlpExporter();
        }
    }
}

/// <summary>A source that is not registered above exports nothing, silently.</summary>
internal static class OrdersGrpcTelemetry
{
    public const string ActivitySourceName = "Orders.Grpc.Api";
}
