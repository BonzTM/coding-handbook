using Microsoft.Extensions.Logging;

using Orders.Grpc.Api.Telemetry;

namespace Orders.Grpc.UnitTests.Fakes;

/// <summary>Keeps the log records with their fields, so a test asserts on values and not on text.</summary>
public sealed class CapturingLoggerProvider : ILoggerProvider
{
    private readonly Lock _gate = new();
    private readonly List<CapturedLogRecord> _records = [];

    public IReadOnlyList<CapturedLogRecord> Snapshot()
    {
        lock (_gate)
        {
            return [.. _records];
        }
    }

    public IReadOnlyList<CapturedLogRecord> AuditRecords()
        => [.. Snapshot().Where(record => record.Field("stream") == "audit")];

    public IReadOnlyList<CapturedLogRecord> AccessRecords()
        => [.. Snapshot().Where(record => record.Message == "request completed")];

    public ILogger CreateLogger(string categoryName) => new CapturingLogger(this, categoryName);

    public void Dispose() => GC.SuppressFinalize(this);

    private void Add(CapturedLogRecord record)
    {
        lock (_gate)
        {
            _records.Add(record);
        }
    }

    private sealed class CapturingLogger(CapturingLoggerProvider owner, string category) : ILogger
    {
        public IDisposable? BeginScope<TState>(TState state)
            where TState : notnull => null;

        public bool IsEnabled(LogLevel logLevel) => true;

        public void Log<TState>(
            LogLevel logLevel,
            EventId eventId,
            TState state,
            Exception? exception,
            Func<TState, Exception?, string> formatter)
        {
            ArgumentNullException.ThrowIfNull(formatter);
            var values = state as IEnumerable<KeyValuePair<string, object?>> ?? [];
            owner.Add(new CapturedLogRecord(
                category,
                logLevel,
                formatter(state, exception),
                exception,
                values.ToDictionary(
                    pair => PlatformLogFormatter.ToFieldName(pair.Key),
                    pair => pair.Value?.ToString(),
                    StringComparer.Ordinal)));
        }
    }
}

public sealed record CapturedLogRecord(
    string Category,
    LogLevel Level,
    string Message,
    Exception? Exception,
    IReadOnlyDictionary<string, string?> Fields)
{
    public string? Field(string name) => Fields.GetValueOrDefault(name);
}
