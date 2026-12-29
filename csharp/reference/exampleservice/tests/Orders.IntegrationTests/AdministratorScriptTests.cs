using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Infrastructure;
using Microsoft.EntityFrameworkCore.Migrations;

using Xunit;

namespace Orders.IntegrationTests;

/// <summary>
/// The SQL script for an administrator (csharp/recipes/add-migration.md). The
/// idempotent form puts each statement into a block, and PostgreSQL does not build
/// an index concurrently inside a block. The tables have their own schema, because
/// another test reads the names in the public one.
/// </summary>
public sealed class AdministratorScriptTests(PostgresFixture postgres)
{
    [Theory]
    [InlineData(MigrationsSqlGenerationOptions.Default, true)]
    [InlineData(MigrationsSqlGenerationOptions.Idempotent, false)]
    public async Task ConcurrentIndex_NeedsThePlainScript(MigrationsSqlGenerationOptions form, bool isAccepted)
    {
        var options = new DbContextOptionsBuilder<IndexContext>().UseNpgsql(
            postgres.OwnerConnectionString, npgsql => npgsql.MigrationsHistoryTable($"history_{(int)form}", "scripts"));
        await using var db = new IndexContext(options.Options);
        string script = db.GetService<IMigrator>().GenerateScript(options: form)
            .Replace("sample", $"sample_{(int)form}", StringComparison.Ordinal);

        var result = await postgres.RunScriptAsync(script);

        Assert.True(isAccepted != result.Stderr.Contains("ERROR", StringComparison.Ordinal), result.Stderr);
    }

    internal sealed class IndexContext(DbContextOptions<IndexContext> options) : DbContext(options);

#pragma warning disable CA1812 // EF Core creates it.
    [DbContext(typeof(IndexContext))]
    [Migration("20260101000000_AddIndex")]
    internal sealed class AddIndex : Migration
    {
        protected override void Up(MigrationBuilder migrationBuilder)
        {
            ArgumentNullException.ThrowIfNull(migrationBuilder);
            migrationBuilder.Sql("CREATE TABLE scripts.sample (id integer);");
            migrationBuilder.Sql("CREATE INDEX CONCURRENTLY ix_sample ON scripts.sample (id);", suppressTransaction: true);
        }
    }
#pragma warning restore CA1812
}
