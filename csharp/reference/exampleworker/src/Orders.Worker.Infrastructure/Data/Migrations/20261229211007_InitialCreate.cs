using System;
using Microsoft.EntityFrameworkCore.Migrations;
using Npgsql.EntityFrameworkCore.PostgreSQL.Metadata;

#nullable disable

namespace Orders.Worker.Infrastructure.Data.Migrations;

/// <inheritdoc />
public partial class _20261229211007_InitialCreate : Migration
{
    /// <inheritdoc />
    protected override void Up(MigrationBuilder migrationBuilder)
    {
        migrationBuilder.CreateTable(
            name: "dead_letters",
            columns: table => new
            {
                queue = table.Column<string>(type: "character varying(256)", maxLength: 256, nullable: false),
                fingerprint = table.Column<string>(type: "character varying(64)", maxLength: 64, nullable: false),
                @class = table.Column<string>(name: "class", type: "character varying(16)", maxLength: 16, nullable: false),
                reason = table.Column<string>(type: "character varying(1024)", maxLength: 1024, nullable: false),
                attempts = table.Column<int>(type: "integer", nullable: false),
                body = table.Column<byte[]>(type: "bytea", nullable: false),
                created_at = table.Column<DateTimeOffset>(type: "timestamp with time zone", nullable: false),
                redriven_at = table.Column<DateTimeOffset>(type: "timestamp with time zone", nullable: true)
            },
            constraints: table =>
            {
                table.PrimaryKey("pk_dead_letters", x => new { x.queue, x.fingerprint });
            });

        migrationBuilder.CreateTable(
            name: "inbox_messages",
            columns: table => new
            {
                consumer = table.Column<string>(type: "character varying(256)", maxLength: 256, nullable: false),
                source = table.Column<string>(type: "character varying(256)", maxLength: 256, nullable: false),
                event_id = table.Column<string>(type: "character varying(256)", maxLength: 256, nullable: false),
                attempts = table.Column<int>(type: "integer", nullable: false),
                received_at = table.Column<DateTimeOffset>(type: "timestamp with time zone", nullable: false),
                processed_at = table.Column<DateTimeOffset>(type: "timestamp with time zone", nullable: true)
            },
            constraints: table =>
            {
                table.PrimaryKey("pk_inbox_messages", x => new { x.consumer, x.source, x.event_id });
            });

        migrationBuilder.CreateTable(
            name: "outbox_messages",
            columns: table => new
            {
                sequence = table.Column<long>(type: "bigint", nullable: false)
                    .Annotation("Npgsql:ValueGenerationStrategy", NpgsqlValueGenerationStrategy.IdentityAlwaysColumn),
                event_id = table.Column<string>(type: "character varying(256)", maxLength: 256, nullable: false),
                event_type = table.Column<string>(type: "character varying(256)", maxLength: 256, nullable: false),
                message_id = table.Column<string>(type: "character varying(256)", maxLength: 256, nullable: false),
                body = table.Column<byte[]>(type: "bytea", nullable: false),
                created_at = table.Column<DateTimeOffset>(type: "timestamp with time zone", nullable: false),
                refusals = table.Column<int>(type: "integer", nullable: false),
                sent_at = table.Column<DateTimeOffset>(type: "timestamp with time zone", nullable: true)
            },
            constraints: table =>
            {
                table.PrimaryKey("pk_outbox_messages", x => x.sequence);
            });

        migrationBuilder.CreateTable(
            name: "shipments",
            columns: table => new
            {
                id = table.Column<Guid>(type: "uuid", nullable: false),
                tenant_id = table.Column<string>(type: "character varying(256)", maxLength: 256, nullable: false),
                order_id = table.Column<string>(type: "character varying(64)", maxLength: 64, nullable: false),
                created_at = table.Column<DateTimeOffset>(type: "timestamp with time zone", nullable: false)
            },
            constraints: table =>
            {
                table.PrimaryKey("pk_shipments", x => x.id);
            });

        migrationBuilder.CreateIndex(
            name: "ix_inbox_messages_received_at",
            table: "inbox_messages",
            column: "received_at");

        migrationBuilder.CreateIndex(
            name: "ix_outbox_messages_sent_at",
            table: "outbox_messages",
            column: "sent_at");

        migrationBuilder.CreateIndex(
            name: "ix_outbox_messages_sequence",
            table: "outbox_messages",
            column: "sequence",
            filter: "sent_at IS NULL");

        migrationBuilder.CreateIndex(
            name: "ix_shipments_tenant_id_order_id",
            table: "shipments",
            columns: new[] { "tenant_id", "order_id" },
            unique: true);
    }

    /// <inheritdoc />
    protected override void Down(MigrationBuilder migrationBuilder)
    {
        migrationBuilder.DropTable(
            name: "dead_letters");

        migrationBuilder.DropTable(
            name: "inbox_messages");

        migrationBuilder.DropTable(
            name: "outbox_messages");

        migrationBuilder.DropTable(
            name: "shipments");
    }
}
