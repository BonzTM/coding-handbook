namespace Orders.Worker.Core.Shipments;

/// <summary>A domain rule rejects a valid event. A retry cannot help (dead-letter class <c>permanent</c>).</summary>
public sealed class RejectedEventException(string message) : Exception(message);
