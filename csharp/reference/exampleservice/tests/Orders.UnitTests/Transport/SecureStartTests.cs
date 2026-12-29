using System.Runtime.CompilerServices;
using System.Text.Json;
using Microsoft.AspNetCore.Hosting;
using Orders.UnitTests.Fakes;
using Xunit;

namespace Orders.UnitTests.Transport;

/// <summary>
/// The service refuses to start without authentication outside Development and
/// Test (platform/security.md, Secure Start). Each case boots the real host
/// with the committed settings files.
/// </summary>
public sealed class SecureStartTests
{
    private const string ConnectionString = "Host=unused;Database=unused;SSL Mode=VerifyFull";

    [Theory]
    [InlineData("Production")]
    [InlineData("Staging")]
    public async Task AuthenticationOff_OutsideDevelopment_FailsStartup(string environment)
    {
        string message = await RefusedStart.MessageAsync(
            environment, ("Auth:Enabled", "false"), ("ConnectionStrings:Default", ConnectionString));

        Assert.Contains("Auth:Enabled is false", message, StringComparison.Ordinal);
    }

    [Fact]
    public async Task CommittedSettings_InProduction_RequireAnIssuer()
    {
        string message = await RefusedStart.MessageAsync("Production", ("ConnectionStrings:Default", ConnectionString));

        Assert.Contains("Auth:Authority is required", message, StringComparison.Ordinal);
    }

    [Theory]
    [InlineData("Auth:Authority")]
    [InlineData("Auth:JwksUrl")]
    public async Task IssuerWithoutHttps_InProduction_FailsStartup(string key)
    {
        string message = await RefusedStart.MessageAsync(
            "Production",
            ("Auth:Authority", TestIssuer.Authority),
            ("Auth:Audience", TestIssuer.Audience),
            ("ConnectionStrings:Default", ConnectionString),
            (key, "http://identity:8090/realms/suite"));

        Assert.Contains($"{key} needs https", message, StringComparison.Ordinal);
    }

    [Theory]
    [InlineData("Host=db;Database=orders")]
    [InlineData("Host=db;Database=orders;SSL Mode=Require")]
    [InlineData("Host=db;Database=orders;SSL Mode=VerifyCA")]
    public async Task DatabaseWithoutServerVerification_FailsStartup(string connectionString)
    {
        string message = await RefusedStart.MessageAsync(
            "Production",
            ("Auth:Authority", TestIssuer.Authority),
            ("Auth:Audience", TestIssuer.Audience),
            ("ConnectionStrings:Default", connectionString));

        Assert.Contains("SSL Mode=VerifyFull", message, StringComparison.Ordinal);
    }

    [Theory]
    [InlineData("Development")]
    [InlineData("Test")]
    public void AuthenticationOff_InDevelopmentAndTest_Starts(string environment)
    {
        using var factory = new EnvironmentFactory(environment, ("Auth:Enabled", "false"));

        using HttpClient client = factory.CreateClient();

        Assert.NotNull(client);
    }

    /// <summary>`dotnet run` has the rules of Production without this profile, and stops.</summary>
    [Fact]
    public void LaunchProfile_IsDevelopment()
    {
        string profile = File.ReadAllText(ProjectFile("Orders.Api/Properties/launchSettings.json"));

        Assert.Equal(
            "Development",
            JsonElement.Parse(profile).GetProperty("profiles").GetProperty("development")
                .GetProperty("environmentVariables").GetProperty("ASPNETCORE_ENVIRONMENT").GetString());
    }

    private static string ProjectFile(string path, [CallerFilePath] string thisFile = "")
        => Path.Combine(Path.GetDirectoryName(thisFile)!, "../../../src", path);

    private sealed class EnvironmentFactory(string environment, params (string Key, string Value)[] settings)
        : OrdersApiFactory
    {
        protected override void ConfigureWebHost(IWebHostBuilder builder)
        {
            base.ConfigureWebHost(builder);
            builder.UseEnvironment(environment);
            builder.UseSetting("ConnectionStrings:Default", ConnectionString);
            foreach (var (key, value) in settings)
            {
                builder.UseSetting(key, value);
            }
        }
    }
}
