using System.Diagnostics.Metrics;

using Microsoft.Extensions.DependencyInjection;

using Orders.UnitTests.Transport;

using Xunit;

namespace Orders.UnitTests.Telemetry;

/// <summary>
/// The request duration has boundaries in seconds (platform/operations.md,
/// Metrics). ASP.NET Core supplies them, and this test notices when it stops.
/// </summary>
public sealed class HistogramTests
{
    [Fact]
    public async Task RequestDuration_HasTheBoundariesOfTheConventions()
    {
        using var factory = new OrdersApiFactory();
        var meters = factory.Services.GetRequiredService<IMeterFactory>();
        IReadOnlyList<double>? boundaries = null;
        using var listener = new MeterListener();
        listener.InstrumentPublished = (instrument, _) =>
        {
            if (instrument is Histogram<double> { Name: "http.server.request.duration" } histogram
                && ReferenceEquals(histogram.Meter.Scope, meters))
            {
                boundaries = histogram.Advice?.HistogramBucketBoundaries;
            }
        };
        listener.Start();
        using var client = factory.CreateClient();

        using var response = await client.SendAsync(HttpMethod.Get, "/orders");

        Assert.Equal([0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1, 2.5, 5, 7.5, 10], boundaries);
    }
}
