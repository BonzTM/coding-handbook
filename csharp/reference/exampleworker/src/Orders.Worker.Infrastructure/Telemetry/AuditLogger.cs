using Microsoft.Extensions.Logging;

using Orders.Worker.Core.Events;

namespace Orders.Worker.Infrastructure.Telemetry;

/// <summary>
/// The audit stream (platform/security.md, Audit). The producer of the event is
/// both the source and the actor. The host fixes the level of this category.
/// </summary>
internal sealed partial class AuditLogger(ILoggerFactory loggerFactory)
{
    private readonly ILogger _logger = loggerFactory.CreateLogger(WorkerTelemetry.AuditCategory);

    public void Changed(CloudEvent cause, string action, string resource)
        => Write(_logger, "audit", cause.Source, cause.Source, cause.TenantId, action, resource, "success");

    [LoggerMessage(Level = LogLevel.Information, Message = "audit event")]
    private static partial void Write(
        ILogger logger,
        string stream,
        string source,
        string actor,
        string tenant,
        string action,
        string resource,
        string result);
}
