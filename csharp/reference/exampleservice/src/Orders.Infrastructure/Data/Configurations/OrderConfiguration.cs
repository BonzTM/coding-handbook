using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Metadata.Builders;

using Orders.Core.Identity;
using Orders.Core.Orders;

namespace Orders.Infrastructure.Data.Configurations;

/// <summary>
/// Mapping for the orders aggregate. The naming convention supplies the
/// snake_case names (csharp/services/database.md, Naming).
/// </summary>
internal sealed class OrderConfiguration : IEntityTypeConfiguration<Order>
{
    public const string TenantExternalReferenceIndex = "ix_orders_tenant_external_reference";

    public void Configure(EntityTypeBuilder<Order> builder)
    {
        builder.ToTable("orders");

        builder.HasKey(o => o.Id);
        builder.Property(o => o.Id).ValueGeneratedNever();

        builder.Property(o => o.TenantId)
            .HasMaxLength(TenantId.MaxLength)
            .IsRequired();

        builder.Property(o => o.ExternalReference)
            .HasMaxLength(Order.MaxReferenceLength)
            .IsRequired();

        builder.Property(o => o.CustomerId)
            .HasMaxLength(Order.MaxCustomerIdLength)
            .IsRequired();

        builder.ComplexProperty(o => o.Total, total =>
        {
            total.Property(m => m.AmountMinor);
            total.Property(m => m.Currency).HasMaxLength(Money.CurrencyLength).IsFixedLength();
        });


        // PostgreSQL xmin: zero-schema-cost concurrency token, bumped by every
        // write (csharp/services/database.md, Concurrency Tokens).
        builder.Property(o => o.Version).IsRowVersion();

        // Uniqueness the database enforces; the repository translates SQLSTATE
        // 23505 on this constraint to DuplicateOrderException.
        builder.HasIndex(o => new { o.TenantId, o.ExternalReference })
            .IsUnique()
            .HasDatabaseName(TenantExternalReferenceIndex);

        // Keyset-pagination index over the stable (tenant, created_at, id) order.
        builder.HasIndex(o => new { o.TenantId, o.CreatedAt, o.Id })
            .HasDatabaseName("ix_orders_tenant_created_id");
    }
}
