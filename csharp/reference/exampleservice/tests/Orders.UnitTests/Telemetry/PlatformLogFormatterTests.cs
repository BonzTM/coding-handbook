using System.Data.Common;
using System.Diagnostics;
using System.Globalization;
using System.Text.Json;

using Microsoft.Extensions.Logging;
using Microsoft.Extensions.Logging.Abstractions;
using Microsoft.Extensions.Time.Testing;

using Orders.Api.Telemetry;
using Orders.UnitTests.Fakes;

using Xunit;

namespace Orders.UnitTests.Telemetry;

/// <summary>The JSON line that the platform reads (platform/operations.md, Logs).</summary>
public sealed partial class PlatformLogFormatterTests
{
    private readonly PlatformLogFormatter _formatter = new(
        new ServiceIdentity("orders", "1.4.0", "production"),
        new FakeTimeProvider(new DateTimeOffset(2026, 7, 1, 12, 0, 0, TimeSpan.Zero)));

    [Fact]
    public void AccessRecord_MatchesThePlatformFixture()
    {
        using var activity = new Activity("request");
        activity.SetIdFormat(ActivityIdFormat.W3C).Start();

        var line = Write(logger => LogAccess(logger, "GET", "/orders/{id}", 200, 12.5));

        FixtureShape.AssertSame(FixtureShape.Load("log-record.json"), line, "logger");
        Assert.Equal("2026-07-01T12:00:00Z", line.GetProperty("timestamp").GetString());
        Assert.Equal("info", line.GetProperty("level").GetString());
        Assert.Equal("request completed", line.GetProperty("message").GetString());
        Assert.Equal(activity.TraceId.ToHexString(), line.GetProperty("trace_id").GetString());
    }

    [Fact]
    public void Message_IsTheTemplate_AndValuesAreFields()
    {
        var line = Write(logger => LogTemplate(logger, "order-1"));

        Assert.Equal("order {OrderId} failed", line.GetProperty("message").GetString());
        Assert.Equal("order-1", line.GetProperty("order_id").GetString());
        Assert.Equal("warn", line.GetProperty("level").GetString());
    }

    [Fact]
    public void Exception_BecomesThreeFields_OnOneLine()
    {
        var line = Write(logger => LogFailure(logger, new InvalidOperationException("line one\nline two")));

        Assert.Equal("error", line.GetProperty("level").GetString());
        Assert.Equal("System.InvalidOperationException", line.GetProperty("error_type").GetString());
        Assert.Equal("line one\nline two", line.GetProperty("error_message").GetString());
        Assert.NotEmpty(line.GetProperty("error_stack").GetString()!);
    }

    public static TheoryData<Exception> ErrorsThatQuoteData()
    {
        Exception[] errors =
        [
            new RefusedByDatabase(),
            new KeyNotFoundException("no 'marked'", new RefusedByDatabase()),
            Assert.Throws<FormatException>(() => int.Parse("marked", CultureInfo.InvariantCulture)),
            Assert.ThrowsAny<JsonException>(() => JsonSerializer.Deserialize<Dictionary<string, int>>("""{"marked": "x"}""")),
            new InvalidOperationException("outer", new ArgumentException("marked")),
        ];
        return [.. errors];
    }

    /// <summary>The value that a driver or a parser refused can be personal data (platform/operations.md, Logs).</summary>
    [Theory]
    [MemberData(nameof(ErrorsThatQuoteData), DisableDiscoveryEnumeration = true)]
    public void TextOfADriverOrParser_IsNotWritten(Exception exception)
    {
        Assert.Contains("marked", exception.ToString(), StringComparison.Ordinal);

        var line = Write(logger => LogFailure(logger, exception));
        var field = Write(logger => LogNested(logger, exception));

        Assert.DoesNotContain("marked", line.GetRawText(), StringComparison.Ordinal);
        Assert.DoesNotContain("marked", field.GetRawText(), StringComparison.Ordinal);
    }

    [Fact]
    public void DatabaseError_HasItsStateAndConstraint()
    {
        var line = Write(logger => LogFailure(logger, new RefusedByDatabase()));

        Assert.Equal("SQLSTATE 23505, constraint ix_orders", line.GetProperty("error_message").GetString());
    }

    [Fact]
    public void FrameworkScopes_AddNothing()
    {
        var line = Write(
            logger => LogTemplate(logger, "order-1"),
            new KeyValuePair<string, object?>[] { new("RequestPath", "/orders/secret"), new("RequestId", "x") });

        Assert.False(line.TryGetProperty("request_path", out _));
        Assert.Equal("request-1", line.GetProperty("request_id").GetString());
    }

    [LoggerMessage(Level = LogLevel.Information, Message = "request completed")]
    private static partial void LogAccess(
        ILogger logger, string httpMethod, string httpRoute, int httpStatus, double durationMs);

    [LoggerMessage(Level = LogLevel.Warning, Message = "order {OrderId} failed")]
    private static partial void LogTemplate(ILogger logger, string orderId);

    [LoggerMessage(Level = LogLevel.Critical, Message = "stopped")]
    private static partial void LogFailure(ILogger logger, Exception exception);

    /// <summary>EF Core passes the exception as a field of the message too.</summary>
    private static void LogNested(ILogger logger, Exception exception)
        => logger.Log(
            LogLevel.Error,
            default,
            new KeyValuePair<string, object?>[] { new("error", exception), new("{OriginalFormat}", "saving failed") },
            exception: null,
            (_, _) => "saving failed");

    private sealed class RefusedByDatabase : DbException
    {
        public RefusedByDatabase()
            : base("duplicate key value (email)=(marked)")
        {
            Data["ConstraintName"] = "ix_orders";
        }

        public override string SqlState => "23505";
    }

    private JsonElement Write(Action<ILogger> log, object? frameworkScope = null)
    {
        var scopes = new LoggerExternalScopeProvider();
        using var output = new StringWriter();
        using var request = scopes.Push(
            new KeyValuePair<string, object?>[] { new(PlatformLogFormatter.RequestIdKey, "request-1") });
        using var framework = frameworkScope is null ? null : scopes.Push(frameworkScope);
        log(new FormattingLogger(_formatter, scopes, output));
        return JsonElement.Parse(Assert.Single(
            output.ToString().Split('\n', StringSplitOptions.RemoveEmptyEntries)));
    }

    private sealed class FormattingLogger(
        PlatformLogFormatter formatter, IExternalScopeProvider scopes, TextWriter output) : ILogger
    {
        public IDisposable? BeginScope<TState>(TState state)
            where TState : notnull => scopes.Push(state);

        public bool IsEnabled(LogLevel logLevel) => true;

        public void Log<TState>(
            LogLevel logLevel,
            EventId eventId,
            TState state,
            Exception? exception,
            Func<TState, Exception?, string> formatterFunction)
            => formatter.Write(
                new LogEntry<TState>(logLevel, "Test", eventId, state, exception, formatterFunction), scopes, output);
    }
}
