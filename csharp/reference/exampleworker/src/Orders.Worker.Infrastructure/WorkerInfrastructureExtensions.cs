using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Options;

using Orders.Worker.Core.Messaging;
using Orders.Worker.Core.Shipments;
using Orders.Worker.Infrastructure.Data;
using Orders.Worker.Infrastructure.Data.Configurations;
using Orders.Worker.Infrastructure.Health;
using Orders.Worker.Infrastructure.Messaging;
using Orders.Worker.Infrastructure.Telemetry;

namespace Orders.Worker.Infrastructure;

/// <summary>The one entry point of the host into Infrastructure.</summary>
public static class WorkerInfrastructureExtensions
{
    public static IServiceCollection AddWorkerInfrastructure(this IServiceCollection services)
    {
        ArgumentNullException.ThrowIfNull(services);
        AddOptions(services);
        services.AddDbContextPool<WorkerDbContext>((provider, options) =>
            options.UseWorkerDatabase(provider.GetRequiredService<IOptions<DatabaseOptions>>().Value.Default));
        services.AddSingleton<DatabasePing>();
        services.AddSingleton(provider =>
            new ConsumerName(provider.GetRequiredService<IOptions<BrokerOptions>>().Value.Consumer));
        services.AddScoped<IShipmentStore, ShipmentStore>();
        services.AddScoped<IDeliveryStore, DeliveryStore>();
        services.AddScoped<ShipmentRequester>();
        services.AddScoped<OutboxRelay>();
        services.AddScoped<DeadLetterRedriver>();

        services.AddSingleton<NatsBroker>();
        services.AddSingleton<IMessageSource>(provider => provider.GetRequiredService<NatsBroker>());
        services.AddSingleton<IEventPublisher>(provider => provider.GetRequiredService<NatsBroker>());
        services.AddSingleton(new RetryPolicy(Random.Shared.NextDouble));
        services.AddSingleton<DeliveryHandler>();
        services.AddSingleton<OutageState>();
        services.AddSingleton<WorkerMetrics>();
        services.AddSingleton<AuditLogger>();

        // The host stops them in the reverse order. The consumer stops first, and
        // the relay then sends the last events.
        services.AddHostedService<RetentionService>();
        services.AddHostedService<QueueMonitorService>();
        services.AddHostedService<OutboxRelayService>();
        services.AddHostedService<EventConsumerService>();

        services.AddHealthChecks()
            .AddCheck<DatabaseReadinessCheck>("database", tags: ["ready"], timeout: TimeSpan.FromSeconds(1))
            .AddCheck<OutageState>("consumer", tags: ["ready"])
            .AddCheck<BrokerReadinessCheck>("broker", tags: ["ready"], timeout: TimeSpan.FromSeconds(1));
        return services;
    }

    /// <summary>`--migrate`: applies the migrations. A normal start never changes the schema.</summary>
    public static async Task MigrateWorkerDatabaseAsync(
        this IHost host, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(host);
        await using var scope = host.Services.CreateAsyncScope();
        await scope.ServiceProvider.GetRequiredService<WorkerDbContext>()
            .Database.MigrateAsync(cancellationToken).ConfigureAwait(false);
    }

    /// <summary>`--redrive invalid|permanent|exhausted`: applies stored dead letters again.</summary>
    public static async Task<(int Applied, int Failed)> RedriveDeadLettersAsync(
        this IHost host, string deadLetterClass, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(host);
        var parsed = DeadLetterClassNames.Parse(deadLetterClass);
        await using var scope = host.Services.CreateAsyncScope();
        return await scope.ServiceProvider.GetRequiredService<DeadLetterRedriver>()
            .RedriveAsync(parsed, cancellationToken).ConfigureAwait(false);
    }

    private static void AddOptions(IServiceCollection services)
    {
        services.AddSingleton<IValidateOptions<BrokerOptions>, BrokerOptionsValidator>();
        services.AddOptions<BrokerOptions>()
            .BindConfiguration(BrokerOptions.SectionName).ValidateDataAnnotations().ValidateOnStart();
        services.AddSingleton<IValidateOptions<DatabaseOptions>, DatabaseOptionsValidator>();
        services.AddOptions<DatabaseOptions>()
            .BindConfiguration(DatabaseOptions.SectionName).ValidateDataAnnotations().ValidateOnStart();
        services.AddOptions<RetentionOptions>()
            .BindConfiguration(RetentionOptions.SectionName).ValidateDataAnnotations().ValidateOnStart();
    }
}
