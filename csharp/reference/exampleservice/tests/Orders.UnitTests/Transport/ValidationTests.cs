using System.Net;
using System.Text.Json;

using Xunit;

namespace Orders.UnitTests.Transport;

/// <summary>A validation failure names each field by its JSON path, with a shared code.</summary>
public sealed class ValidationTests : IClassFixture<OrdersApiFactory>
{
    private readonly OrdersApiFactory _factory;

    public ValidationTests(OrdersApiFactory factory)
    {
        _factory = factory;
    }

    [Theory]
    [InlineData("""{"quantity":"3"}""", "quantity", "invalid_type")]
    [InlineData("""{"quantity":1.5}""", "quantity", "invalid_type")]
    [InlineData("""{"total":{"amountMinor":true}}""", "total.amountMinor", "invalid_type")]
    [InlineData("""{"total":7}""", "total", "invalid_type")]
    [InlineData("""{"priority":1}""", "priority", "unknown_field")]
    [InlineData("""{"Quantity":1}""", "Quantity", "unknown_field")]
    [InlineData("""{"total":{"amount":1}}""", "total.amount", "unknown_field")]
    public async Task BodyThatDoesNotBind_NamesTheField(string body, string field, string code)
    {
        Assert.Equal([$"{field}:{code}"], await PostAsync(body));
    }

    [Theory]
    [InlineData("externalReference", "", "required")]
    [InlineData("externalReference", "a\\u0000b", "invalid_format")]
    [InlineData("externalReference", "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx", "too_long")]
    public async Task InvalidReference_HasOneCode(string field, string value, string code)
    {
        Assert.Equal([$"{field}:{code}"], await PostAsync(OrdersClient.OrderBody(value)));
    }

    [Fact]
    public async Task EmptyObject_NamesEveryRequiredField()
    {
        Assert.Equal(
            ["customerId:required", "externalReference:required", "quantity:required", "total:required"],
            await PostAsync("{}"));
    }

    [Fact]
    public async Task NestedValues_HaveAFullPath()
    {
        string body = """
            {"externalReference":"r","customerId":"c","quantity":1001,"total":{"amountMinor":-1,"currency":"usd"}}
            """;

        Assert.Equal(
            ["quantity:out_of_range", "total.amountMinor:out_of_range", "total.currency:invalid_format"],
            await PostAsync(body));
    }

    [Theory]
    [InlineData("\"Confirmed\"", "not_allowed")]
    [InlineData("\"unknown\"", "not_allowed")]
    [InlineData("2", "invalid_type")]
    public async Task InvalidStatus_HasACode(string status, string code)
    {
        using var client = _factory.CreateClient();

        using var response = await client.SendAsync(
            HttpMethod.Put,
            $"/orders/{Guid.CreateVersion7()}",
            $$"""{"quantity":1,"status":{{status}},"expectedVersion":1}""");

        Assert.Equal([$"status:{code}"], await ErrorsAsync(response));
    }

    [Theory]
    [InlineData("pageSize=many", "pageSize:invalid_type")]
    [InlineData("pageSize=-1", "pageSize:out_of_range")]
    [InlineData("cursor=broken", "cursor:invalid_format")]
    public async Task InvalidListParameter_HasACode(string query, string expected)
    {
        using var client = _factory.CreateClient();

        using var response = await client.SendAsync(HttpMethod.Get, $"/orders?{query}");

        Assert.Equal([expected], await ErrorsAsync(response));
    }

    private static async Task<string[]> ErrorsAsync(HttpResponseMessage response)
    {
        var body = await response.ReadJsonAsync();
        Assert.True(response.StatusCode == HttpStatusCode.BadRequest, body.ToString());
        Assert.Equal("validation_failed", body.GetProperty("code").GetString());
        return
        [
            .. body.GetProperty("errors").EnumerateArray().Select(Describe).Order(StringComparer.Ordinal),
        ];
    }

    private static string Describe(JsonElement error)
    {
        Assert.False(string.IsNullOrWhiteSpace(error.GetProperty("message").GetString()));
        return $"{error.GetProperty("field").GetString()}:{error.GetProperty("code").GetString()}";
    }

    private async Task<string[]> PostAsync(string body)
    {
        using var client = _factory.CreateClient();
        using var response = await client.PostOrderAsync(body);
        return await ErrorsAsync(response);
    }
}
