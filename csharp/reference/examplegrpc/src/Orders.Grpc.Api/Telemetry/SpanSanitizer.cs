using System.Diagnostics;

using OpenTelemetry;

namespace Orders.Grpc.Api.Telemetry;

/// <summary>
/// Keeps data out of spans (platform/operations.md, Traces). Register it before
/// the exporter.
/// </summary>
internal sealed class SpanSanitizer : BaseProcessor<Activity>
{
    /// <summary>
    /// Npgsql adds each exception to its span, with the complete text. An event
    /// cannot change later, so the safe text must be there first.
    /// </summary>
    private readonly ActivityListener _exceptions = new()
    {
        ShouldListenTo = static _ => true,
        ExceptionRecorder = static (Activity _, Exception exception, ref TagList tags) =>
        {
            tags.Add("exception.message", ErrorText.Message(exception));
            tags.Add("exception.stacktrace", ErrorText.Stack(exception));
        },
    };

    public SpanSanitizer()
    {
        ActivitySource.AddActivityListener(_exceptions);
    }

    public override void OnEnd(Activity data)
    {
        ArgumentNullException.ThrowIfNull(data);
        // The instrumentations hide the values of a query and keep the names, and
        // a name can be data. The value null removes the tag.
        data.SetTag("url.query", null);
        if (data.GetTagItem("url.full") is string url && url.IndexOf('?', StringComparison.Ordinal) is >= 0 and var end)
        {
            data.SetTag("url.full", url[..end]);
        }

        if (data.StatusDescription is not null)
        {
            data.SetStatus(data.Status); // The description repeats an exception. error.type stays.
        }
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            _exceptions.Dispose();
        }

        base.Dispose(disposing);
    }
}
