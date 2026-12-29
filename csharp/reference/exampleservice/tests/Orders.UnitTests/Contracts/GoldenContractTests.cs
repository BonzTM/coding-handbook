using System.Runtime.CompilerServices;
using System.Text.Json;

using Orders.Api.Contracts;
using Orders.Core.Orders;
using Orders.UnitTests.Transport;

using Xunit;

namespace Orders.UnitTests.Contracts;

/// <summary>
/// The committed files are the contract (csharp/quality/testing.md). To change
/// it, run the tests with UPDATE_GOLDEN=1 and review the diff like an API change.
/// </summary>
public sealed class GoldenContractTests
{
    [Fact]
    public void OrderResponse_MatchesTheCommittedFile()
        => AssertGolden(
            "tests/Orders.UnitTests/TestData/order-response.json",
            JsonSerializer.Serialize(SampleOrder(), OrdersJsonContext.Default.OrderResponse));

    [Fact]
    public void OrderListResponse_MatchesTheCommittedFile()
    {
        var page = new OrderListResponse { Items = [SampleOrder()], NextCursor = "opaque" };

        AssertGolden(
            "tests/Orders.UnitTests/TestData/order-list-response.json",
            JsonSerializer.Serialize(page, OrdersJsonContext.Default.OrderListResponse));
    }

    [Fact]
    public async Task OpenApiDocument_MatchesTheCommittedFile()
    {
        using var factory = new OrdersApiFactory();
        using var client = factory.CreateClient();

        using var response = await client.SendAsync(HttpMethod.Get, "/openapi/v1.json");

        string document = await response.Content.ReadAsStringAsync(TestContext.Current.CancellationToken);
        AssertGolden("api/openapi.json", document);
    }

    private static OrderResponse SampleOrder() => new()
    {
        Id = "0197b0c0-2f9d-7c7a-8b1e-3f2a4d5e6f70",
        ExternalReference = "ref-0042",
        CustomerId = "cust-7",
        Quantity = 3,
        Total = new MoneyResponse(1999, "USD"),
        Status = OrderStatus.Confirmed,
        Version = 41,
        CreatedAt = new DateTimeOffset(2026, 7, 1, 12, 0, 0, TimeSpan.Zero),
        UpdatedAt = new DateTimeOffset(2026, 7, 1, 12, 30, 0, TimeSpan.Zero),
    };

    private static void AssertGolden(string path, string actual, [CallerFilePath] string thisFile = "")
    {
        string file = Path.Combine(Path.GetDirectoryName(thisFile)!, "..", "..", "..", path);
        actual = actual.ReplaceLineEndings("\n");
        if (Environment.GetEnvironmentVariable("UPDATE_GOLDEN") == "1")
        {
            File.WriteAllText(file, actual + "\n");
        }

        Assert.True(File.Exists(file), $"{path} is missing. Run the tests with UPDATE_GOLDEN=1.");
        Assert.Equal(File.ReadAllText(file).ReplaceLineEndings("\n").TrimEnd('\n'), actual);
    }
}
