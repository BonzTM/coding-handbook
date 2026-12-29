using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Diagnostics;
using Microsoft.EntityFrameworkCore.Infrastructure;
using Microsoft.EntityFrameworkCore.Storage;
using Microsoft.Extensions.Options;

using Npgsql;

using Orders.Worker.Infrastructure.Data;
using Orders.Worker.Infrastructure.Messaging;

using Testcontainers.Nats;
using Testcontainers.PostgreSql;

using Xunit;

[assembly: AssemblyFixture(typeof(Orders.Worker.IntegrationTests.WorkerFixture))]

namespace Orders.Worker.IntegrationTests;

/// <summary>
/// One PostgreSQL and one NATS container for the assembly
/// (csharp/quality/testing.md, Integration Defaults). Each test makes its own
/// database, because the relay and the dead letters are global to one.
/// </summary>
public sealed class WorkerFixture : IAsyncLifetime
{
    /// <summary>The collection of the tests that publish. They count messages, so they cannot run in parallel.</summary>
    public const string SharedStream = "shared stream";

    private const long MemoryLimit = 1L << 30;

    private readonly PostgreSqlContainer _postgres =
        new PostgreSqlBuilder("postgres:19.0-alpine") // the images of docker-compose.yml
            .WithCreateParameterModifier(parameters => parameters.HostConfig!.Memory = MemoryLimit)
            .Build();

    private readonly NatsContainer _nats =
        new NatsBuilder("nats:2.15.4-alpine")
            .WithCreateParameterModifier(parameters => parameters.HostConfig!.Memory = MemoryLimit)
            .Build();

    public string NatsServers => _nats.GetConnectionString();

    public async ValueTask InitializeAsync()
    {
        await Task.WhenAll(
            _postgres.StartAsync(TestContext.Current.CancellationToken),
            _nats.StartAsync(TestContext.Current.CancellationToken));
    }

    public async ValueTask DisposeAsync()
    {
        await _postgres.DisposeAsync();
        await _nats.DisposeAsync();
    }

    /// <summary>A new database with the committed migrations, for the user of the application.</summary>
    public async Task<string> CreateDatabaseAsync(CancellationToken cancellationToken)
    {
        var connection = new NpgsqlConnectionStringBuilder(_postgres.GetConnectionString())
        {
            Database = $"worker_{Guid.NewGuid():N}",
        };
        await using var owner = CreateContext(connection.ConnectionString);
        await owner.GetService<IRelationalDatabaseCreator>().CreateAsync(cancellationToken);
        string roles = await File.ReadAllTextAsync("roles.sql", cancellationToken);
        await owner.Database.ExecuteSqlRawAsync(roles, cancellationToken);
        await owner.Database.MigrateAsync(cancellationToken);
        (connection.Username, connection.Password) = ("app", "app");
        return connection.ConnectionString;
    }

    /// <summary>The owner of the schema, for a test that changes it.</summary>
    public WorkerDbContext CreateOwnerContext(string connectionString)
    {
        var owner = new NpgsqlConnectionStringBuilder(_postgres.GetConnectionString())
        {
            Database = new NpgsqlConnectionStringBuilder(connectionString).Database,
        };
        return CreateContext(owner.ConnectionString);
    }

    internal static DatabasePing CreatePing(string connectionString)
        => new(Options.Create(new DatabaseOptions { Default = connectionString }));

    public static WorkerDbContext CreateContext(string connectionString, params IInterceptor[] interceptors)
    {
        var options = new DbContextOptionsBuilder<WorkerDbContext>();
        options.UseWorkerDatabase(connectionString).AddInterceptors(interceptors);
        return new WorkerDbContext(options.Options);
    }

    /// <summary>A broker with its own durable consumer, so tests do not take each other's messages.</summary>
    internal NatsBroker CreateBroker(string consumer) => new(Options.Create(new BrokerOptions
    {
        Servers = NatsServers,
        Consumer = consumer,
        CreateStream = true,
    }));
}
