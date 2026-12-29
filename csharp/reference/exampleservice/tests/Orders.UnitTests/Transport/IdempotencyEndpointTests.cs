using System.Net;

using Orders.UnitTests.Fakes;

using Xunit;

namespace Orders.UnitTests.Transport;

/// <summary>
/// The Idempotency-Key contract at the HTTP boundary (platform/http-contract.md,
/// Idempotent Writes). The integration suite proves the transaction.
/// </summary>
public sealed class IdempotencyEndpointTests : IDisposable
{
    private readonly JwtApiFactory _factory = new();
    private readonly HttpClient _client;
    private readonly string _token;

    public IdempotencyEndpointTests()
    {
        _client = _factory.CreateClient();
        _token = _factory.Issuer.CreateToken();
    }

    [Theory]
    [InlineData(null)]
    [InlineData("two words")]
    [InlineData("\"quoted\"")]
    public async Task InvalidKey_Is400(string? key)
    {
        using var response = await PostAsync(OrdersClient.OrderBody(), key);

        await AssertCodeAsync(response, HttpStatusCode.BadRequest, "idempotency_key_invalid");
    }

    [Fact]
    public async Task Retry_ReplaysTheSameBytes_WithoutASecondEffect()
    {
        using var first = await PostAsync(OrdersClient.OrderBody());
        using var retry = await PostAsync(OrdersClient.OrderBody());

        Assert.Equal(HttpStatusCode.Created, retry.StatusCode);
        Assert.False(first.Headers.Contains("Idempotency-Replayed"));
        Assert.Equal("true", Assert.Single(retry.Headers.GetValues("Idempotency-Replayed")));
        Assert.Equal(first.Headers.Location, retry.Headers.Location);
        Assert.Equal(await ReadAsync(first), await ReadAsync(retry));
        Assert.Single(_factory.Logs.AuditRecords(), record => record.Field("action") == "orders.create");
    }

    [Fact]
    public async Task SameKeyForAnotherBody_Is422()
    {
        using var first = await PostAsync(OrdersClient.OrderBody("ref-1"));
        using var second = await PostAsync(OrdersClient.OrderBody("ref-2"));

        await AssertCodeAsync(second, HttpStatusCode.UnprocessableEntity, "idempotency_key_reused");
    }

    [Fact]
    public async Task DuplicateDuringTheFirstRequest_Is409WithRetryAfter()
    {
        var entered = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        var release = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        _factory.Repository.BeforeEach = _ =>
        {
            entered.SetResult();
            return release.Task;
        };

        var first = PostAsync(OrdersClient.OrderBody());
        await entered.Task.WaitAsync(TestContext.Current.CancellationToken);
        using var duplicate = await PostAsync(OrdersClient.OrderBody());
        release.SetResult();
        using var completed = await first;

        await AssertCodeAsync(duplicate, HttpStatusCode.Conflict, "idempotency_in_progress");
        Assert.NotNull(duplicate.Headers.RetryAfter);
        Assert.Equal(HttpStatusCode.Created, completed.StatusCode);
    }

    [Fact]
    public async Task FailedRequest_StoresNothing()
    {
        _factory.Repository.BeforeEach = _ => throw new InvalidOperationException("no database");
        using var failed = await PostAsync(OrdersClient.OrderBody());
        _factory.Repository.BeforeEach = _ => Task.CompletedTask;

        using var retry = await PostAsync(OrdersClient.OrderBody());

        Assert.Equal(HttpStatusCode.InternalServerError, failed.StatusCode);
        Assert.Equal(HttpStatusCode.Created, retry.StatusCode);
    }

    [Theory]
    [InlineData("user-2", "tenant-1")]
    [InlineData("user-1", "tenant-2")]
    public async Task SameKeyOfAnotherCaller_DoesNotReplay(string subject, string tenant)
    {
        using var first = await PostAsync(OrdersClient.OrderBody("ref-1"));
        string other = _factory.Issuer.CreateToken(new TokenSpec { Subject = subject, Tenant = tenant });

        using var response = await _client.PostOrderAsync(OrdersClient.OrderBody("ref-2"), token: other);

        Assert.Equal(HttpStatusCode.Created, response.StatusCode);
        Assert.False(response.Headers.Contains("Idempotency-Replayed"));
    }

    public void Dispose()
    {
        _client.Dispose();
        _factory.Dispose();
    }

    private static Task<string> ReadAsync(HttpResponseMessage response)
        => response.Content.ReadAsStringAsync(TestContext.Current.CancellationToken);

    private static async Task AssertCodeAsync(HttpResponseMessage response, HttpStatusCode status, string code)
    {
        Assert.Equal(status, response.StatusCode);
        Assert.Equal(code, (await response.ReadJsonAsync()).GetProperty("code").GetString());
    }

    private Task<HttpResponseMessage> PostAsync(string body, string? key = "key-1")
        => _client.PostOrderAsync(body, key, _token);
}
