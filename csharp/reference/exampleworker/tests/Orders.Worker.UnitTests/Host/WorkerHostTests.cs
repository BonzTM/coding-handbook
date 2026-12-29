using System.Net;

using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.Mvc.Testing;
using Microsoft.AspNetCore.TestHost;
using Microsoft.Extensions.DependencyInjection;
using Microsoft.Extensions.Hosting;
using Microsoft.Extensions.Options;

using Orders.Worker.Infrastructure;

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

    private sealed class WorkerFactory(string environment, params (string Key, string Value)[] settings)
        : WebApplicationFactory<Program>
    {
        protected override void ConfigureWebHost(IWebHostBuilder builder)
        {
            builder.UseEnvironment(environment);
            builder.UseSetting("ConnectionStrings:Default", "Host=127.0.0.1;Port=1;Database=worker");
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
