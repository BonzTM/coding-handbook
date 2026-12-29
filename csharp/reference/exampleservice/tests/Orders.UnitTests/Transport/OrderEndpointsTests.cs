using System.Net;
using System.Text.Json;

using Orders.UnitTests.Fakes;

using Xunit;

namespace Orders.UnitTests.Transport;

/// <summary>The success paths and the domain failures of the orders resource, through the real pipeline.</summary>
public sealed class OrderEndpointsTests : IDisposable
{
    private readonly OrdersApiFactory _factory = new();
    private readonly HttpClient _client;

    public OrderEndpointsTests()
    {
        _client = _factory.CreateClient();
    }

    [Fact]
    public async Task Create_Returns201WithLocationAndOrder()
    {
        using var response = await _client.PostOrderAsync(OrdersClient.OrderBody("ref-create", quantity: 3));

        Assert.Equal(HttpStatusCode.Created, response.StatusCode);
        var order = await response.ReadJsonAsync();
        Assert.Equal($"/orders/{Id(order)}", response.Headers.Location?.ToString());
        Assert.Equal("pending", order.GetProperty("status").GetString());
        Assert.Equal(3, order.GetProperty("quantity").GetInt32());
        Assert.Equal("2026-07-01T12:00:00Z", order.GetProperty("createdAt").GetString());
        Assert.Equal("""{"amountMinor":1999,"currency":"USD"}""", order.GetProperty("total").GetRawText());
    }

    [Fact]
    public async Task Create_SameReferenceTwice_IsADuplicate()
    {
        await _client.CreateAsync("ref-dup");

        using var response = await _client.PostOrderAsync(OrdersClient.OrderBody("ref-dup"), key: "other-key");

        await AssertCodeAsync(response, HttpStatusCode.Conflict, "duplicate_order");
    }

    [Fact]
    public async Task Get_ReturnsTheCreatedOrder()
    {
        var created = await _client.CreateAsync("ref-get");

        using var response = await _client.SendAsync(HttpMethod.Get, $"/orders/{Id(created)}");

        Assert.Equal(HttpStatusCode.OK, response.StatusCode);
        Assert.Equal(created.GetRawText(), (await response.ReadJsonAsync()).GetRawText());
        Assert.True(response.Headers.CacheControl?.NoStore);
    }

    [Fact]
    public async Task List_PagesToTheEnd_InThePlatformShape()
    {
        for (int i = 0; i < 3; i++)
        {
            _factory.Time.Advance(TimeSpan.FromSeconds(1)); // distinct creation times
            await _client.CreateAsync($"ref-{i}");
        }

        using var firstResponse = await _client.SendAsync(HttpMethod.Get, "/orders?pageSize=2");
        var first = await firstResponse.ReadJsonAsync();
        string cursor = first.GetProperty("nextCursor").GetString()!;
        using var secondResponse = await _client.SendAsync(HttpMethod.Get, $"/orders?pageSize=2&cursor={cursor}");
        var second = await secondResponse.ReadJsonAsync();

        FixtureShape.AssertSame(FixtureShape.Load("page.json"), second);
        Assert.Equal(["ref-0", "ref-1"], References(first));
        Assert.Equal(["ref-2"], References(second));
        Assert.Equal(JsonValueKind.Null, second.GetProperty("nextCursor").ValueKind);
    }

    [Fact]
    public async Task List_WithoutOrders_IsAnEmptyArray()
    {
        using var response = await _client.SendAsync(HttpMethod.Get, "/orders?pageSize=1000");

        Assert.Equal("""{"items":[],"nextCursor":null}""", (await response.ReadJsonAsync()).GetRawText());
    }

    [Fact]
    public async Task Update_ChangesTheOrder()
    {
        var created = await _client.CreateAsync("ref-update");

        using var response = await UpdateAsync(created, "confirmed");

        Assert.Equal(HttpStatusCode.OK, response.StatusCode);
        var order = await response.ReadJsonAsync();
        Assert.Equal(7, order.GetProperty("quantity").GetInt32());
        Assert.Equal("confirmed", order.GetProperty("status").GetString());
    }

    [Fact]
    public async Task Update_WithAStaleVersion_Is409()
    {
        var created = await _client.CreateAsync("ref-stale");

        using var response = await UpdateAsync(created, "confirmed", versionOffset: 1);

        await AssertCodeAsync(response, HttpStatusCode.Conflict, "version_conflict");
    }

    [Fact]
    public async Task Update_OfACancelledOrder_BreaksADomainRule()
    {
        var created = await _client.CreateAsync("ref-closed");
        using var cancel = await UpdateAsync(created, "cancelled");
        Assert.Equal(HttpStatusCode.OK, cancel.StatusCode);

        using var response = await UpdateAsync(created, "confirmed");

        await AssertCodeAsync(response, HttpStatusCode.UnprocessableEntity, "order_closed");
    }

    [Fact]
    public async Task Delete_RemovesTheOrder()
    {
        string path = $"/orders/{Id(await _client.CreateAsync("ref-delete"))}";

        using var deleted = await _client.SendAsync(HttpMethod.Delete, path);
        using var read = await _client.SendAsync(HttpMethod.Get, path);

        Assert.Equal(HttpStatusCode.NoContent, deleted.StatusCode);
        Assert.Equal(HttpStatusCode.NotFound, read.StatusCode);
    }

    public void Dispose()
    {
        _client.Dispose();
        _factory.Dispose();
    }

    private static string Id(JsonElement order) => order.GetProperty("id").GetString()!;

    private static IEnumerable<string?> References(JsonElement page)
        => page.GetProperty("items").EnumerateArray().Select(item => item.GetProperty("externalReference").GetString());

    private static async Task AssertCodeAsync(HttpResponseMessage response, HttpStatusCode status, string code)
    {
        Assert.Equal(status, response.StatusCode);
        Assert.Equal(code, (await response.ReadJsonAsync()).GetProperty("code").GetString());
    }

    private Task<HttpResponseMessage> UpdateAsync(JsonElement order, string status, uint versionOffset = 0)
    {
        uint version = order.GetProperty("version").GetUInt32() + versionOffset;
        return _client.SendAsync(
            HttpMethod.Put,
            $"/orders/{Id(order)}",
            $$"""{"quantity":7,"status":"{{status}}","expectedVersion":{{version}}}""");
    }
}
