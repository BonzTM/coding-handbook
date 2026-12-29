namespace Orders.Worker.Infrastructure.Data;

/// <summary>The durable consumer of this process. It is a part of the inbox key.</summary>
internal sealed record ConsumerName(string Value);
