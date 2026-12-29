// The composition root (csharp/services/eventing-and-messaging.md). It wires the
// process. It holds no business rules.

using Orders.Worker.Infrastructure;
using Orders.Worker.Lifecycle;
using Orders.Worker.Telemetry;

var builder = WebApplication.CreateBuilder(args);

builder.Services.AddSingleton(TimeProvider.System);
builder.AddServiceTelemetry();
builder.Services.AddWorkerInfrastructure();
builder.AddWorkerLifecycle();

var app = builder.Build();
app.MapProbes();

switch (args)
{
    case ["--migrate"]:
        await app.MigrateWorkerDatabaseAsync();
        break;
    case ["--redrive", var deadLetterClass]:
        var (applied, failed) = await app.RedriveDeadLettersAsync(deadLetterClass);
        await Console.Out.WriteLineAsync($"applied: {applied}, still failing: {failed}");
        break;
    default:
        await app.RunAsync();
        break;
}

// WebApplicationFactory<Program> in the public test classes needs a public type.
#pragma warning disable CA1515 // Consider making public types internal
public partial class Program;
#pragma warning restore CA1515
