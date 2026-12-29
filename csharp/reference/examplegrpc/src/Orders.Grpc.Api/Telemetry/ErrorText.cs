using System.Data.Common;
using System.Net.Sockets;
using System.Text;
using System.Text.Json;

using Microsoft.Extensions.Options;

namespace Orders.Grpc.Api.Telemetry;

/// <summary>
/// The text of an exception for logs and spans (platform/operations.md, Logs). A
/// driver, a parser or a converter can quote the value that it refused, for
/// example <c>invalid input syntax for type date: "..."</c>. So only known texts
/// pass: the exceptions of this service, and a few types that name no value. For
/// any other type, the type and the stack must be enough.
/// </summary>
internal static class ErrorText
{
    private static readonly string _ownNamespace = typeof(ErrorText).Namespace!.Split('.')[0] + ".";

    /// <summary>Exact types. A derived type, for example of a driver, does not pass.</summary>
    private static readonly HashSet<Type> _safe =
    [
        typeof(HttpRequestException), typeof(InvalidOperationException), typeof(IOException),
        typeof(NotSupportedException), typeof(ObjectDisposedException), typeof(OperationCanceledException),
        typeof(OptionsValidationException), typeof(SocketException), typeof(TaskCanceledException),
        typeof(TimeoutException),
    ];

    public static string Message(Exception exception) => exception switch
    {
        DbException { SqlState: { } state } when exception.Data["ConstraintName"] is string constraint
            => $"SQLSTATE {state}, constraint {constraint}",
        DbException { SqlState: { } state } => $"SQLSTATE {state}",
        JsonException json => $"line {json.LineNumber}, byte {json.BytePositionInLine}",
        _ when IsKnown(exception.GetType()) => exception.Message,
        _ => exception.GetType().Name,
    };

    /// <summary>The type, the safe text and the frames of each exception in the chain, from outside to inside.</summary>
    public static string Stack(Exception exception)
    {
        var text = new StringBuilder();
        for (Exception? current = exception; current is not null; current = current.InnerException)
        {
            text.Append(current.GetType().FullName).Append(": ").AppendLine(Message(current));
            text.AppendLine(current.StackTrace);
        }

        return text.ToString().TrimEnd();
    }

    private static bool IsKnown(Type type)
        => _safe.Contains(type) || type.FullName!.StartsWith(_ownNamespace, StringComparison.Ordinal);
}
