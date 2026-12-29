using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Metadata.Builders;

using Orders.Worker.Core.Events;
using Orders.Worker.Core.Messaging;
using Orders.Worker.Core.Shipments;

namespace Orders.Worker.Infrastructure.Data.Configurations;

internal sealed class ShipmentConfiguration : IEntityTypeConfiguration<Shipment>
{
    public void Configure(EntityTypeBuilder<Shipment> builder)
    {
        builder.HasKey(s => s.Id);
        builder.Property(s => s.Id).ValueGeneratedNever();
        builder.Property(s => s.TenantId).HasMaxLength(CloudEvent.MaxAttributeLength);
        builder.Property(s => s.OrderId).HasMaxLength(OrderPlaced.MaxOrderIdLength);
        builder.HasIndex(s => new { s.TenantId, s.OrderId }).IsUnique(); // one shipment for each order
    }
}

internal sealed class InboxMessageConfiguration : IEntityTypeConfiguration<InboxMessage>
{
    public void Configure(EntityTypeBuilder<InboxMessage> builder)
    {
        builder.HasKey(m => new { m.Source, m.EventId });
        builder.Property(m => m.Source).HasMaxLength(CloudEvent.MaxAttributeLength);
        builder.Property(m => m.EventId).HasMaxLength(CloudEvent.MaxAttributeLength);
        builder.HasIndex(m => m.ProcessedAt); // for the retention job
    }
}

internal sealed class OutboxMessageConfiguration : IEntityTypeConfiguration<OutboxMessage>
{
    public void Configure(EntityTypeBuilder<OutboxMessage> builder)
    {
        builder.HasKey(m => m.Sequence);
        builder.Property(m => m.Sequence).UseIdentityAlwaysColumn();
        builder.Property(m => m.EventId).HasMaxLength(CloudEvent.MaxAttributeLength);
        builder.Property(m => m.EventType).HasMaxLength(CloudEvent.MaxAttributeLength);
        // Small, because it holds only the rows that wait.
        builder.HasIndex(m => m.Sequence).HasFilter("sent_at IS NULL");
        builder.HasIndex(m => m.SentAt); // for the retention job
    }
}

internal sealed class FailedAttemptConfiguration : IEntityTypeConfiguration<FailedAttempt>
{
    public void Configure(EntityTypeBuilder<FailedAttempt> builder)
    {
        builder.HasKey(a => a.Fingerprint);
        builder.Property(a => a.Fingerprint).HasMaxLength(64);
        builder.HasIndex(a => a.UpdatedAt); // for the retention job
    }
}

internal sealed class DeadLetterRecordConfiguration : IEntityTypeConfiguration<DeadLetterRecord>
{
    public const int MaxReasonLength = 1_024;

    public void Configure(EntityTypeBuilder<DeadLetterRecord> builder)
    {
        builder.ToTable("dead_letters");
        builder.HasKey(d => d.Fingerprint);
        builder.Property(d => d.Fingerprint).HasMaxLength(64);
        builder.Property(d => d.Class).HasMaxLength(16).HasConversion(
            value => DeadLetterClassNames.ToName(value), name => DeadLetterClassNames.Parse(name));
        builder.Property(d => d.Reason).HasMaxLength(MaxReasonLength);
    }
}

/// <summary>The names in the database, in the metrics and on the command line.</summary>
internal static class DeadLetterClassNames
{
    public static string ToName(DeadLetterClass value) => value switch
    {
        DeadLetterClass.Invalid => "invalid",
        DeadLetterClass.Permanent => "permanent",
        DeadLetterClass.Exhausted => "exhausted",
        _ => throw new ArgumentOutOfRangeException(nameof(value), value, "The class has no name."),
    };

    public static DeadLetterClass Parse(string name) => name switch
    {
        "invalid" => DeadLetterClass.Invalid,
        "permanent" => DeadLetterClass.Permanent,
        "exhausted" => DeadLetterClass.Exhausted,
        _ => throw new ArgumentException($"'{name}' is not a dead-letter class: invalid, permanent, exhausted.", nameof(name)),
    };
}
