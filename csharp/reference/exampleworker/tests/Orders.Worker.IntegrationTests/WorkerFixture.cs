using Microsoft.EntityFrameworkCore;
using Microsoft.EntityFrameworkCore.Diagnostics;
using Microsoft.Extensions.Options;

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

    /// <summary>A new database with the committed migrations.</summary>
    public async Task<string> CreateDatabaseAsync(CancellationToken cancellationToken)
    {
        string connectionString = _postgres.GetConnectionString()
            .Replace("Database=postgres", $"Database=worker_{Guid.NewGuid():N}", StringComparison.Ordinal);
        await using var db = CreateContext(connectionString);
        await db.Database.MigrateAsync(cancellationToken);
        return connectionString;
    }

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
