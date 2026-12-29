using System.Diagnostics;
using System.Threading.Channels;

using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.TestHost;

using OpenTelemetry;
using OpenTelemetry.Trace;

using Orders.Api.Telemetry;
using Orders.UnitTests.Transport;

using Xunit;

namespace Orders.UnitTests.Telemetry;

/// <summary>A span has no query string (platform/operations.md, Traces).</summary>
public sealed class SpanTests
{
    [Fact]
    public async Task ServerSpan_HasNoQuery()
    {
        using var factory = new RecordingFactory();
        using var client = factory.CreateClient();
        string path = $"/orders/{Guid.NewGuid()}"; // The source is shared with parallel tests.

        using var response = await client.SendAsync(HttpMethod.Get, path + "?email=user%40example.com");

        // The span ends after the client has the response.
        var span = await factory.Spans.ReadAllAsync(TestContext.Current.CancellationToken)
            .FirstAsync(span => Equals(span.GetTagItem("url.path"), path), TestContext.Current.CancellationToken);
        Assert.Null(span.GetTagItem("url.query"));
        Assert.DoesNotContain(span.TagObjects, tag => tag.Value is string text && text.Contains("email", StringComparison.Ordinal));
    }

    [Fact]
    public void ClientSpan_KeepsTheUrlWithoutItsQuery()
    {
        using var span = new Activity("GET");
        span.SetTag("url.full", "https://payments.example.com/v1/charges?token=secret");
        using var remover = new QueryStringRemover();

        remover.OnEnd(span);

        Assert.Equal("https://payments.example.com/v1/charges", span.GetTagItem("url.full"));
    }

    private sealed class RecordingFactory : OrdersApiFactory
    {
        private readonly Channel<Activity> _spans = Channel.CreateUnbounded<Activity>();

        public ChannelReader<Activity> Spans => _spans.Reader;

        protected override void ConfigureWebHost(IWebHostBuilder builder)
        {
            base.ConfigureWebHost(builder);
            builder.ConfigureTestServices(services =>
                services.ConfigureOpenTelemetryTracerProvider(tracing => tracing.AddProcessor(new Recorder(_spans.Writer))));
        }
    }

    private sealed class Recorder(ChannelWriter<Activity> spans) : BaseProcessor<Activity>
    {
        public override void OnEnd(Activity data) => spans.TryWrite(data);
    }
}
