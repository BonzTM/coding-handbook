namespace Orders.Worker.Core.Events;

/// <summary>The message cannot be parsed or validated. A retry cannot help (dead-letter class <c>invalid</c>).</summary>
public sealed class InvalidEventException(string message, Exception? innerException = null)
    : Exception(message, innerException);
