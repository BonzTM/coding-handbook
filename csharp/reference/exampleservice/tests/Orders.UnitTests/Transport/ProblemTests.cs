using System.Data.Common;
using System.Net;
using System.Text;
using System.Text.Json;

using Microsoft.Extensions.Logging;

using Orders.Core;
using Orders.UnitTests.Fakes;

using Xunit;

namespace Orders.UnitTests.Transport;

/// <summary>Every failure has the shared body, a request ID and the security headers (platform/http-contract.md, Errors).</summary>
public sealed class ProblemTests : IDisposable
{
    private const string Order = "/orders/0197b0c0-2f9d-7c7a-8b1e-3f2a4d5e6f70";

    private readonly OrdersApiFactory _factory = new();

    public static TheoryData<string, string, string?, int, string> Failures() => new()
    {
        { "GET", "/absent", null, 404, "not_found" },
        { "GET", "/orders/not-a-uuid", null, 404, "not_found" },
        { "GET", Order, null, 404, "not_found" },
        { "PATCH", "/orders", "{}", 405, "method_not_allowed" },
        { "PUT", Order, "{", 400, "malformed_request" },
        { "PUT", Order, """{"quantity":1,}""", 400, "malformed_request" },
        { "PUT", Order, "", 400, "malformed_request" },
        { "PUT", Order, "[]", 400, "validation_failed" },
        { "GET", "/orders?pageSize=many", null, 400, "validation_failed" },
        { "GET", "/orders?pageSize=0", null, 400, "validation_failed" },
        { "GET", "/orders?cursor=broken", null, 400, "validation_failed" },
        { "POST", "/orders", null, 400, "malformed_request" },
    };

    [Theory]
    [MemberData(nameof(Failures))]
    public async Task ClientError_HasTheSharedFormat(string method, string path, string? body, int status, string code)
    {
        using var client = _factory.CreateClient();

        using var response = await client.SendAsync(new HttpMethod(method), path, body);

        await AssertProblemAsync(response, (HttpStatusCode)status, code);
    }

    [Fact]
    public async Task WrongMethod_NamesTheAllowedOnes()
    {
        using var client = _factory.CreateClient();

        using var response = await client.SendAsync(HttpMethod.Patch, "/orders", "{}");

        Assert.Equal(["GET", "POST"], response.Content.Headers.Allow.Order(StringComparer.Ordinal));
    }

    [Fact]
    public async Task OtherContentType_IsUnsupported()
    {
        using var client = _factory.CreateClient();
        using var content = new StringContent(OrdersClient.OrderBody(), Encoding.UTF8, "text/plain");

        using var response = await client.PutAsync(
            new Uri(Order, UriKind.Relative), content, TestContext.Current.CancellationToken);

        await AssertProblemAsync(response, HttpStatusCode.UnsupportedMediaType, "unsupported_media_type");
    }

    [Fact]
    public async Task UnhandledError_IsOpaque_AndLoggedOnce()
    {
        _factory.Repository.BeforeEach = _ => throw new InvalidOperationException("secret detail");
        using var client = _factory.CreateClient();

        using var response = await client.SendAsync(HttpMethod.Get, Order);

        await AssertProblemAsync(response, HttpStatusCode.InternalServerError, "internal_error");
        Assert.Single(_factory.Logs.Snapshot(), record => record.Level == LogLevel.Error);
    }

    [Fact]
    public async Task DatabaseOutage_IsUnavailable_AndLoggedOnce()
    {
        _factory.Repository.BeforeEach = _ => throw new InvalidOperationException("retries", new Outage());
        using var client = _factory.CreateClient();

        using var response = await client.SendAsync(HttpMethod.Get, Order);

        await AssertProblemAsync(response, HttpStatusCode.ServiceUnavailable, "dependency_unavailable");
        Assert.Single(_factory.Logs.Snapshot(), record => record.Level == LogLevel.Error);
    }

    [Fact]
    public async Task DependencyThatTimedOut_IsUnavailable()
    {
        _factory.Repository.BeforeEach = _ => throw new DependencyUnavailableException("payments", new TimeoutException());
        using var client = _factory.CreateClient();

        using var response = await client.SendAsync(HttpMethod.Get, Order);

        await AssertProblemAsync(response, HttpStatusCode.ServiceUnavailable, "dependency_unavailable");
        Assert.Single(_factory.Logs.Snapshot(), record => record.Level == LogLevel.Error);
    }

    [Fact]
    public async Task SlowRequest_EndsAtTheDeadline()
    {
        using var factory = new ShortDeadlineFactory();
        factory.Repository.BeforeEach = token => Task.Delay(Timeout.Infinite, token);
        using var client = factory.CreateClient();

        using var response = await client.SendAsync(HttpMethod.Get, Order);

        await AssertProblemAsync(response, HttpStatusCode.GatewayTimeout, "deadline_exceeded");
    }

    [Fact]
    public async Task BodyOverTheLimit_IsTooLarge()
    {
        using var factory = new OrdersApiFactory();
        factory.UseKestrel(0); // The test server has no body limit.
        using var client = factory.CreateClient();
        string body = OrdersClient.OrderBody(new string('x', 1024 * 1024));

        using var response = await client.PostOrderAsync(body);

        await AssertProblemAsync(response, HttpStatusCode.RequestEntityTooLarge, "payload_too_large");
    }

    [Fact]
    public async Task Bodies_MatchThePlatformFixtures()
    {
        using var client = _factory.CreateClient();

        using var error = await client.SendAsync(HttpMethod.Get, Order);
        using var validation = await client.PostOrderAsync("{}");

        FixtureShape.AssertSame(FixtureShape.Load("problem.json"), await error.ReadJsonAsync());
        var expected = FixtureShape.Load("problem-validation.json");
        var actual = await validation.ReadJsonAsync();
        FixtureShape.AssertSame(expected, actual);
        FixtureShape.AssertSame(expected.GetProperty("errors")[0], actual.GetProperty("errors")[0]);
    }

    public void Dispose() => _factory.Dispose();

    private static async Task AssertProblemAsync(HttpResponseMessage response, HttpStatusCode status, string code)
    {
        string text = await response.Content.ReadAsStringAsync(TestContext.Current.CancellationToken);
        Assert.True(status == response.StatusCode, $"{response.StatusCode}: {text}");
        Assert.Equal("application/problem+json", response.Content.Headers.ContentType?.MediaType);
        var body = JsonElement.Parse(text);
        Assert.Equal(code, body.GetProperty("code").GetString());
        Assert.Equal("/problems/" + code.Replace('_', '-'), body.GetProperty("type").GetString());
        Assert.Equal((int)status, body.GetProperty("status").GetInt32());
        Assert.Equal(
            Assert.Single(response.Headers.GetValues("X-Request-Id")), body.GetProperty("requestId").GetString());
        Assert.Equal("nosniff", Assert.Single(response.Headers.GetValues("X-Content-Type-Options")));
        Assert.Equal("no-referrer", Assert.Single(response.Headers.GetValues("Referrer-Policy")));
        AssertNoInternals(text);
    }

    /// <summary>The framework's own 400 text names the DTO type, so this test guards the replacement.</summary>
    private static void AssertNoInternals(string text)
    {
        foreach (string internalText in new[] { "Orders.", "System.", "Request ", "secret", "Exception", "retries" })
        {
            Assert.DoesNotContain(internalText, text, StringComparison.Ordinal);
        }
    }

    private sealed class ShortDeadlineFactory : OrdersApiFactory
    {
        protected override Dictionary<string, string?> Settings { get; } = new(StringComparer.Ordinal)
        {
            ["Server:RequestTimeout"] = "00:00:00.100",
        };
    }

    private sealed class Outage() : DbException("connection refused")
    {
        public override bool IsTransient => true;
    }
}
