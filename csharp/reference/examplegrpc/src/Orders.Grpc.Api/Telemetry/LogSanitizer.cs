using OpenTelemetry;
using OpenTelemetry.Logs;

namespace Orders.Grpc.Api.Telemetry;

/// <summary>
/// Gives exported log records the same safe text as the console
/// (<see cref="ErrorText"/>). The exporter would write the complete exception.
/// EF Core also passes an exception as a normal field.
/// </summary>
internal sealed class LogSanitizer : BaseProcessor<LogRecord>
{
    public override void OnEnd(LogRecord data)
    {
        ArgumentNullException.ThrowIfNull(data);
        List<KeyValuePair<string, object?>> fields =
        [
            .. (data.Attributes ?? []).Select(field => field.Value is Exception nested
                ? KeyValuePair.Create<string, object?>(field.Key, ErrorText.Message(nested))
                : field),
        ];
        if (data.Exception is { } exception)
        {
            fields.Add(new("exception.type", exception.GetType().FullName));
            fields.Add(new("exception.message", ErrorText.Message(exception)));
            fields.Add(new("exception.stacktrace", ErrorText.Stack(exception)));
            data.Exception = null;
        }

        data.Attributes = fields;
    }
}
