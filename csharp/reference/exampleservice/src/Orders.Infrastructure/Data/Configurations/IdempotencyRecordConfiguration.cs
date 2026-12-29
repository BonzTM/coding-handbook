using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Metadata.Builders;

using Orders.Core.Idempotency;
using Orders.Core.Identity;
using Orders.Infrastructure.Data.Idempotency;

namespace Orders.Infrastructure.Data.Configurations;

internal sealed class IdempotencyRecordConfiguration : IEntityTypeConfiguration<IdempotencyRecord>
{
    private const int FingerprintLength = 64; // SHA-256 as hex
    private const int MaxContentTypeLength = 128;
    private const int MaxLocationLength = 256;

    public void Configure(EntityTypeBuilder<IdempotencyRecord> builder)
    {
        builder.ToTable("idempotency_keys");

        // The key is the scope. The primary key is the last guard if two
        // transactions ever run without the advisory lock.
        builder.HasKey(r => new { r.TenantId, r.Subject, r.Operation, r.Key });
        builder.Property(r => r.TenantId).HasMaxLength(TenantId.MaxLength);
        builder.Property(r => r.Subject).HasMaxLength(IdempotencyScope.MaxSubjectLength);
        builder.Property(r => r.Operation).HasMaxLength(IdempotencyScope.MaxOperationLength);
        builder.Property(r => r.Key).HasMaxLength(IdempotencyScope.MaxKeyLength);
        builder.Property(r => r.Fingerprint).HasMaxLength(FingerprintLength);
        builder.Property(r => r.ContentType).HasMaxLength(MaxContentTypeLength);
        builder.Property(r => r.Location).HasMaxLength(MaxLocationLength);

        // The retention job deletes by age.
        builder.HasIndex(r => r.CreatedAt);
    }
}
