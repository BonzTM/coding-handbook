using Microsoft.AspNetCore.Hosting;
using Microsoft.Extensions.Options;

using Xunit;

namespace Orders.UnitTests.Transport;

/// <summary>
/// The service refuses to start without authentication outside Development and
/// Test (platform/security.md, Secure Start). Each case boots the real host
/// with the committed settings files.
/// </summary>
public sealed class SecureStartTests
{
    private const string ConnectionString = "Host=unused;Database=unused";

    [Theory]
    [InlineData("Production")]
    [InlineData("Staging")]
    public void AuthenticationOff_OutsideDevelopment_FailsStartup(string environment)
    {
        using var factory = new EnvironmentFactory(environment, ("Auth:Enabled", "false"));

        var error = Assert.Throws<OptionsValidationException>(factory.CreateClient);

        Assert.Contains("Auth:Enabled is false", error.Message, StringComparison.Ordinal);
    }

    [Fact]
    public void CommittedSettings_InProduction_RequireAnIssuer()
    {
        using var factory = new EnvironmentFactory("Production");

        var error = Assert.Throws<OptionsValidationException>(factory.CreateClient);

        Assert.Contains("Auth:Authority is required", error.Message, StringComparison.Ordinal);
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
