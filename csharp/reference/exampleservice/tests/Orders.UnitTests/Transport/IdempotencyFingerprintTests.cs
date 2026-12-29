using Microsoft.AspNetCore.Http;

using Orders.Api.Contracts;
using Orders.Api.Idempotency;

using Xunit;

namespace Orders.UnitTests.Transport;

/// <summary>What makes two requests with one key the same request (platform/http-contract.md, Idempotent Writes).</summary>
public sealed class IdempotencyFingerprintTests
{
    [Theory]
    [InlineData("1", "", "2", "")]
    [InlineData("1", "?copies=1", "1", "?copies=2")]
    public void AnotherPathOrQuery_IsAnotherRequest(string id, string query, string otherId, string otherQuery)
        => Assert.NotEqual(Fingerprint(id, query, quantity: 1), Fingerprint(otherId, otherQuery, quantity: 1));

    [Fact]
    public void AnotherBody_IsAnotherRequest()
        => Assert.NotEqual(Fingerprint("1", "", quantity: 1), Fingerprint("1", "", quantity: 2));

    [Fact]
    public void TheSameRequest_HasTheSameFingerprint()
        => Assert.Equal(Fingerprint("1", "?a=b", quantity: 1), Fingerprint("1", "?a=b", quantity: 1));

    private static string Fingerprint(string id, string query, int quantity)
    {
        var request = new DefaultHttpContext().Request;
        request.RouteValues["id"] = id;
        request.QueryString = new QueryString(query);
        return IdempotencyKey.Fingerprint(
            request, new CreateOrderRequest { Quantity = quantity }, OrdersJsonContext.Default.CreateOrderRequest);
    }
}
