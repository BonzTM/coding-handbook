using System.Diagnostics.Metrics;

using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Diagnostics.Metrics.Testing;
using Microsoft.Extensions.Logging.Abstractions;
using Microsoft.Extensions.Time.Testing;

using Orders.Worker.Core.Messaging;
using Orders.Worker.Core.Shipments;
using Orders.Worker.Infrastructure.Messaging;
using Orders.Worker.Infrastructure.Telemetry;

namespace Orders.Worker.UnitTests.Fakes;

/// <summary>The real delivery handler with fakes behind its ports and a clock that the test moves.</summary>
internal sealed class HandlerHarness : IDisposable
{
    private readonly ServiceProvider _services;

    public HandlerHarness()
    {
        _services = new ServiceCollection()
            .AddMetrics()
            .AddSingleton<IShipmentStore>(Shipments)
            .AddSingleton<IDeadLetterStore>(DeadLetters)
            .AddSingleton<TimeProvider>(Time)
            .AddScoped<ShipmentRequester>()
            .BuildServiceProvider();
        var meters = _services.GetRequiredService<IMeterFactory>();
        Durations = new MetricCollector<double>(meters, WorkerTelemetry.Name, "messaging.process.duration", Time);
        Handler = new DeliveryHandler(
            _services.GetRequiredService<IServiceScopeFactory>(),
            new RetryPolicy(() => 0.5),
            new WorkerMetrics(meters),
            Time,
            NullLogger<DeliveryHandler>.Instance);
    }

    public FakeShipmentStore Shipments { get; } = new();

    public FakeDeadLetterStore DeadLetters { get; } = new();

    public FakeTimeProvider Time { get; } = new();

    /// <summary>Reads only the meter of this harness, so parallel tests cannot disturb it.</summary>
    public MetricCollector<double> Durations { get; }

    public DeliveryHandler Handler { get; }

    public void Dispose()
    {
        Durations.Dispose();
        _services.Dispose();
    }
}
