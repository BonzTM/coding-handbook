using System.Net;
using System.Runtime.CompilerServices;
using System.Text.Json;
using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.Mvc.Testing;
using Microsoft.AspNetCore.TestHost;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Logging;
using Microsoft.Extensions.Options;
using Orders.Worker.Infrastructure;
using Orders.Worker.Infrastructure.Telemetry;
using Xunit;

namespace Orders.Worker.UnitTests.Host;

/// <summary>The real host without its dependencies: what refuses to start, and what the probes say.</summary>
public sealed class WorkerHostTests
{
    [Theory]
    [InlineData("Production")]
    [InlineData("Staging")]
    public void AnonymousBroker_OutsideDevelopment_FailsStartup(string environment)
    {
        using var factory = new WorkerFactory(environment, ("Broker:CredentialsFile", ""));

        var error = Assert.Throws<OptionsValidationException>(factory.CreateClient);

        Assert.Contains("Broker:CredentialsFile is required", error.Message, StringComparison.Ordinal);
    }

    [Theory]
    [InlineData("ConnectionStrings:Default")]
    [InlineData("Broker:Servers")]
    public void MissingSetting_FailsStartup(string key)
    {
        using var factory = new WorkerFactory("Production", (key, ""));

        Assert.Contains(key, Assert.Throws<OptionsValidationException>(factory.CreateClient).Message, StringComparison.Ordinal);
    }

    [Theory]
    [InlineData("Host=db;Database=worker")]
    [InlineData("Host=db;Database=worker;SSL Mode=Require")]
    [InlineData("Host=db;Database=worker;SSL Mode=VerifyCA")]
    public void DatabaseWithoutServerVerification_FailsStartup(string connectionString)
    {
        using var factory = new WorkerFactory("Production", ("ConnectionStrings:Default", connectionString));

        var error = Assert.Throws<OptionsValidationException>(factory.CreateClient);

        Assert.Contains("SSL Mode=VerifyFull", error.Message, StringComparison.Ordinal);
    }

    [Fact]
    public void AuditRecords_IgnoreTheLogLevel()
    {
        using var factory = new WorkerFactory("Production", ("Logging:LogLevel:Default", "Error"));
        var loggers = factory.Services.GetRequiredService<ILoggerFactory>();

        Assert.True(loggers.CreateLogger(WorkerTelemetry.AuditCategory).IsEnabled(LogLevel.Information));
        Assert.False(loggers.CreateLogger("Orders.Worker").IsEnabled(LogLevel.Warning));
    }

    [Fact]
    public async Task WithoutDependencies_IsAlive_AndNotReady()
    {
        using var factory = new WorkerFactory("Production");
        using var client = factory.CreateClient();

        Assert.Equal(HttpStatusCode.OK, await ProbeAsync(client, "/livez"));
        Assert.Equal(HttpStatusCode.ServiceUnavailable, await ProbeAsync(client, "/readyz"));
    }

    private static async Task<HttpStatusCode> ProbeAsync(HttpClient client, string path)
    {
        using var response = await client.GetAsync(
            new Uri(path, UriKind.Relative), TestContext.Current.CancellationToken);
        return response.StatusCode;
    }

    private static bool IsWorkerLoop(ServiceDescriptor service)
        => service.ServiceType == typeof(IHostedService)
            && service.ImplementationType?.Assembly == typeof(WorkerInfrastructureExtensions).Assembly;

    /// <summary>`dotnet run` has the rules of Production without this profile, and stops.</summary>
    [Fact]
    public void LaunchProfile_IsDevelopment()
    {
        string profile = File.ReadAllText(ProjectFile("Orders.Worker/Properties/launchSettings.json"));

        Assert.Equal(
            "Development",
            JsonElement.Parse(profile).GetProperty("profiles").GetProperty("development")
                .GetProperty("environmentVariables").GetProperty("ASPNETCORE_ENVIRONMENT").GetString());
    }

    private static string ProjectFile(string path, [CallerFilePath] string thisFile = "")
        => Path.Combine(Path.GetDirectoryName(thisFile)!, "../../../src", path);

    private sealed class WorkerFactory(string environment, params (string Key, string Value)[] settings)
        : WebApplicationFactory<Program>
    {
        protected override void ConfigureWebHost(IWebHostBuilder builder)
        {
            builder.UseEnvironment(environment);
            builder.UseSetting("ConnectionStrings:Default", "Host=127.0.0.1;Port=1;Database=worker;SSL Mode=VerifyFull");
            builder.UseSetting("Broker:Servers", "nats://127.0.0.1:1");
            builder.UseSetting("Broker:CredentialsFile", "/var/run/secrets/nats/worker.creds");
            foreach (var (key, value) in settings)
            {
                builder.UseSetting(key, value);
            }

            // The loops would only wait for a database that does not exist.
            builder.ConfigureTestServices(services =>
            {
                foreach (var loop in services.Where(IsWorkerLoop).ToArray())
                {
                    services.Remove(loop);
                }
            });
        }
    }
}
