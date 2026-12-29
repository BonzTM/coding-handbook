using System.Net;

using Orders.Api.Middleware;

using Xunit;

namespace Orders.UnitTests.Transport;

/// <summary>The request ID contract (platform/http-contract.md, Headers And Limits).</summary>
public sealed class RequestIdTests : IClassFixture<OrdersApiFactory>
{
    private readonly OrdersApiFactory _factory;

    public RequestIdTests(OrdersApiFactory factory)
    {
        _factory = factory;
    }

    [Fact]
    public async Task WellFormedId_IsReturned()
    {
        Assert.Equal("caller-42", await RoundTripAsync("caller-42"));
    }

    [Fact]
    public async Task MalformedId_IsReplaced()
    {
        string returned = await RoundTripAsync("bad id with spaces");

        Assert.True(Guid.TryParse(returned, out _), returned);
    }

    [Theory]
    [InlineData("abc-1.2_3", true)]
    [InlineData("trace:span/1", false)]
    [InlineData("line\nfeed", false)]
    [InlineData("trailing\n", false)]
    [InlineData("", false)]
    public void IsWellFormed_AllowsOnlyTheContractCharacters(string candidate, bool expected)
    {
        Assert.Equal(expected, RequestIdMiddleware.IsWellFormed(candidate));
    }

    [Fact]
    public void IsWellFormed_BoundsTheLength()
    {
        Assert.True(RequestIdMiddleware.IsWellFormed(new string('a', 64)));
        Assert.False(RequestIdMiddleware.IsWellFormed(new string('a', 65)));
    }

    private async Task<string> RoundTripAsync(string id)
    {
        using var client = _factory.CreateClient();
        using var request = new HttpRequestMessage(HttpMethod.Get, "/livez");
        request.Headers.TryAddWithoutValidation(RequestIdMiddleware.HeaderName, id);
        using var response = await client.SendAsync(request, TestContext.Current.CancellationToken);
        Assert.Equal(HttpStatusCode.OK, response.StatusCode);
        return Assert.Single(response.Headers.GetValues(RequestIdMiddleware.HeaderName));
    }
}
