using System.Runtime.CompilerServices;
using System.Text.Json;
using Microsoft.AspNetCore.Hosting;
using Microsoft.Extensions.Options;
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
    public void AuthenticationOff_OutsideDevelopment_FailsStartup(string environment)
    {
        using var factory = new EnvironmentFactory(environment, ("Auth:Enabled", "false"), ("Tls:AllowPlaintext", "true"));

        var error = Assert.Throws<OptionsValidationException>(factory.CreateClient);

        Assert.Contains("Auth:Enabled is false", error.Message, StringComparison.Ordinal);
    }

    [Fact]
    public void CommittedSettings_InProduction_RequireAnIssuer()
    {
        using var factory = new EnvironmentFactory("Production", ("Tls:AllowPlaintext", "true"));

        var error = Assert.Throws<OptionsValidationException>(factory.CreateClient);

        Assert.Contains("Auth:Authority is required", error.Message, StringComparison.Ordinal);
    }

    [Fact]
    public void ProxyListWithEveryAddress_FailsStartup()
    {
        using var factory = new EnvironmentFactory("Development", ("TrustedProxies:Networks:0", "0.0.0.0/0"));

        var error = Assert.Throws<OptionsValidationException>(factory.CreateClient);

        Assert.Contains("TrustedProxies:Networks", error.Message, StringComparison.Ordinal);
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
