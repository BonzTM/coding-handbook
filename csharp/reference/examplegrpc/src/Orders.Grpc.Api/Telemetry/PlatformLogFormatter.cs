using System.Buffers;
using System.Diagnostics;
using System.Globalization;
using System.Text;
using System.Text.Encodings.Web;
using System.Text.Json;

using Microsoft.Extensions.Logging.Abstractions;
using Microsoft.Extensions.Logging.Console;

namespace Orders.Grpc.Api.Telemetry;

/// <summary>
/// Writes each log entry as one JSON object in the shared format
/// (platform/operations.md, Logs). The framework's entries pass through here too,
/// so the service has no plain-text lines. The message is the constant template;
/// every value is a snake_case field.
/// </summary>
internal sealed class PlatformLogFormatter(ServiceIdentity identity, TimeProvider time) : ConsoleFormatter(FormatterName)
{
    public const string FormatterName = "platform";
    public const string RequestIdKey = "request_id";

    private const string TemplateKey = "{OriginalFormat}";

    // A log line is not HTML. The default encoder makes every quote in a stack
    // trace unreadable.
    private static readonly JsonWriterOptions _json = new() { Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping };

    public override void Write<TState>(
        in LogEntry<TState> logEntry, IExternalScopeProvider? scopeProvider, TextWriter textWriter)
    {
        ArgumentNullException.ThrowIfNull(textWriter);
        var fields = new Dictionary<string, object?>(StringComparer.Ordinal);
        scopeProvider?.ForEachScope(static (scope, target) => AddRequestId(scope, target), fields);
        string? template = AddState(logEntry.State, fields);
        string message = template ?? logEntry.Formatter?.Invoke(logEntry.State, null) ?? string.Empty;
        AddError(logEntry.Exception, fields);

        var buffer = new ArrayBufferWriter<byte>();
        using (var json = new Utf8JsonWriter(buffer, _json))
        {
            json.WriteStartObject();
            json.WriteString("timestamp", time.GetUtcNow().UtcDateTime);
            json.WriteString("level", Level(logEntry.LogLevel));
            json.WriteString("message", message);
            json.WriteString("logger", logEntry.Category);
            WriteIdentity(json);
            WriteSpan(json);
            foreach (var (name, value) in fields)
            {
                WriteField(json, name, value);
            }

            json.WriteEndObject();
        }

        textWriter.WriteLine(Encoding.UTF8.GetString(buffer.WrittenSpan));
    }

    /// <summary>`HttpStatus` and `httpStatus` become `http_status`.</summary>
    internal static string ToFieldName(string name) => JsonNamingPolicy.SnakeCaseLower.ConvertName(name);

    /// <summary>
    /// The request middleware owns this scope value. Other framework scopes repeat
    /// it under other names, or hold the raw path.
    /// </summary>
    private static void AddRequestId(object? scope, Dictionary<string, object?> fields)
    {
        if (scope is IEnumerable<KeyValuePair<string, object?>> values)
        {
            foreach (var (key, value) in values.Where(pair => pair.Key == RequestIdKey))
            {
                fields[key] = value;
            }
        }
    }

    private static string? AddState<TState>(TState state, Dictionary<string, object?> fields)
    {
        string? template = null;
        if (state is IEnumerable<KeyValuePair<string, object?>> values)
        {
            foreach (var (key, value) in values)
            {
                if (key == TemplateKey)
                {
                    template = value?.ToString();
                }
                else
                {
                    fields[ToFieldName(key)] = value is Exception nested ? ErrorText.Message(nested) : value;
                }
            }
        }

        return template;
    }

    private static void AddError(Exception? exception, Dictionary<string, object?> fields)
    {
        if (exception is not null)
        {
            fields["error_type"] = exception.GetType().FullName;
            fields["error_message"] = ErrorText.Message(exception);
            fields["error_stack"] = ErrorText.Stack(exception);
        }
    }

    private static string Level(LogLevel level) => level switch
    {
        LogLevel.Trace or LogLevel.Debug => "debug",
        LogLevel.Information => "info",
        LogLevel.Warning => "warn",
        _ => "error",
    };

    private static void WriteField(Utf8JsonWriter json, string name, object? value)
    {
        switch (value)
        {
            case null:
                json.WriteNull(name);
                break;
            case bool flag:
                json.WriteBoolean(name, flag);
                break;
            case int or long or uint or short or byte:
                json.WriteNumber(name, Convert.ToInt64(value, CultureInfo.InvariantCulture));
                break;
            case double number when double.IsFinite(number):
                json.WriteNumber(name, number);
                break;
            default:
                json.WriteString(name, Convert.ToString(value, CultureInfo.InvariantCulture));
                break;
        }
    }

    private static void WriteSpan(Utf8JsonWriter json)
    {
        if (Activity.Current is { IdFormat: ActivityIdFormat.W3C } activity)
        {
            json.WriteString("trace_id", activity.TraceId.ToHexString());
            json.WriteString("span_id", activity.SpanId.ToHexString());
        }
    }

    private void WriteIdentity(Utf8JsonWriter json)
    {
        json.WriteString("service", identity.Name);
        json.WriteString("version", identity.Version);
        json.WriteString("environment", identity.Environment);
    }
}
