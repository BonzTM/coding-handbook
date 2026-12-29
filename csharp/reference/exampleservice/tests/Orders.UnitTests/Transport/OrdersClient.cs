using System.Net;
using System.Net.Http.Headers;
using System.Text;
using System.Text.Json;

using Xunit;

namespace Orders.UnitTests.Transport;

/// <summary>Request helpers. They send raw JSON, so a DTO change cannot hide a contract change.</summary>
internal static class OrdersClient
{
    public static string OrderBody(string reference = "ref-1", int quantity = 1)
        => $$"""
            {
              "externalReference": "{{reference}}",
              "customerId": "cust-1",
              "quantity": {{quantity}},
              "total": { "amountMinor": 1999, "currency": "USD" }
            }
            """;

    public static StringContent Json(string body) => new(body, Encoding.UTF8, "application/json");

    public static async Task<HttpResponseMessage> PostOrderAsync(
        this HttpClient client, string body, string? key = "key-1", string? token = null)
    {
        using var request = new HttpRequestMessage(HttpMethod.Post, "/orders") { Content = Json(body) };
        if (key is not null)
        {
            request.Headers.Add("Idempotency-Key", key);
        }

        request.Headers.Authorization = Bearer(token);
        return await client.SendAsync(request, TestContext.Current.CancellationToken);
    }

    public static async Task<HttpResponseMessage> SendAsync(
        this HttpClient client, HttpMethod method, string path, string? body = null, string? token = null)
    {
        using var request = new HttpRequestMessage(method, path);
        if (body is not null)
        {
            request.Content = Json(body);
        }

        request.Headers.Authorization = Bearer(token);
        return await client.SendAsync(request, TestContext.Current.CancellationToken);
    }

    public static async Task<JsonElement> ReadJsonAsync(this HttpResponseMessage response)
        => JsonElement.Parse(await response.Content.ReadAsStringAsync(TestContext.Current.CancellationToken));

    public static async Task<JsonElement> CreateAsync(this HttpClient client, string reference)
    {
        using var response = await client.PostOrderAsync(OrderBody(reference), key: $"key-{reference}");
        Assert.Equal(HttpStatusCode.Created, response.StatusCode);
        return await response.ReadJsonAsync();
    }

    private static AuthenticationHeaderValue? Bearer(string? token)
        => token is null ? null : new AuthenticationHeaderValue("Bearer", token);
}
