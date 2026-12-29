using System.Runtime.CompilerServices;
using System.Text.Json;
using Microsoft.AspNetCore.Hosting;
using Orders.Grpc.UnitTests.Fakes;
using Xunit;

namespace Orders.Grpc.UnitTests.Transport;

/// <summary>
/// The service refuses to start without authentication outside Development and
/// Test (platform/security.md, Secure Start). Each case boots the real host
/// with the committed settings files.
/// </summary>
public sealed class SecureStartTests
{

    [Theory]
    [InlineData("Production")]
    [InlineData("Staging")]
    public async Task AuthenticationOff_OutsideDevelopment_FailsStartup(string environment)
    {
        string message = await RefusedStart.MessageAsync(environment, ("Auth:Enabled", "false"), ("Tls:AllowPlaintext", "true"));

        Assert.Contains("Auth:Enabled is false", message, StringComparison.Ordinal);
    }

    [Fact]
    public async Task CommittedSettings_InProduction_RequireAnIssuer()
    {
        string message = await RefusedStart.MessageAsync("Production", ("Tls:AllowPlaintext", "true"));

        Assert.Contains("Auth:Authority is required", message, StringComparison.Ordinal);
    }

    [Fact]
    public async Task ProxyListWithEveryAddress_FailsStartup()
    {
        string message = await RefusedStart.MessageAsync("Development", ("TrustedProxies:Networks:0", "0.0.0.0/0"));

        Assert.Contains("TrustedProxies:Networks", message, StringComparison.Ordinal);
    }

    [Theory]
    [InlineData("Development")]
    [InlineData("Test")]
    public void AuthenticationOff_InDevelopmentAndTest_Starts(string environment)
    {
        using var factory = new EnvironmentFactory(environment, ("Auth:Enabled", "false"), ("Tls:AllowPlaintext", "true"));

        using HttpClient client = factory.CreateClient();

        Assert.NotNull(client);
    }

    /// <summary>`dotnet run` has the rules of Production without this profile, and stops.</summary>
    [Fact]
    public void LaunchProfile_IsDevelopment()
    {
        string profile = File.ReadAllText(ProjectFile("Orders.Grpc.Api/Properties/launchSettings.json"));

        Assert.Equal(
            "Development",
            JsonElement.Parse(profile).GetProperty("profiles").GetProperty("development")
                .GetProperty("environmentVariables").GetProperty("ASPNETCORE_ENVIRONMENT").GetString());
    }

    private static string ProjectFile(string path, [CallerFilePath] string thisFile = "")
        => Path.Combine(Path.GetDirectoryName(thisFile)!, "../../../src", path);

    private sealed class EnvironmentFactory(string environment, params (string Key, string Value)[] settings)
        : OrdersGrpcFactory
    {
        protected override void ConfigureWebHost(IWebHostBuilder builder)
        {
            base.ConfigureWebHost(builder);
            builder.UseEnvironment(environment);
            foreach (var (key, value) in settings)
            {
                builder.UseSetting(key, value);
            }
        }
    }
}
