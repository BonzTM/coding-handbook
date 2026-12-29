using System.Diagnostics;

using OpenTelemetry;

namespace Orders.Grpc.Api.Telemetry;

/// <summary>
/// Removes query strings from spans (platform/operations.md, Traces). The
/// instrumentations hide the values but keep the names, and a name can be data.
/// Register it before the exporter.
/// </summary>
internal sealed class QueryStringRemover : BaseProcessor<Activity>
{
    public override void OnEnd(Activity data)
    {
        ArgumentNullException.ThrowIfNull(data);
        data.SetTag("url.query", null); // null removes the tag
        if (data.GetTagItem("url.full") is string url && url.IndexOf('?', StringComparison.Ordinal) is >= 0 and var end)
        {
            data.SetTag("url.full", url[..end]);
        }
    }
}
