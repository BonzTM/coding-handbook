using System.Net;
using System.Text;
using System.Text.Json;

using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.Mvc.Testing;
using Microsoft.EntityFrameworkCore;
using Microsoft.Extensions.DependencyInjection;

using Npgsql;

using Orders.Infrastructure.Data;

using Xunit;

namespace Orders.IntegrationTests;

/// <summary>The complete service against the real database.</summary>
public sealed class ApiEndToEndTests(PostgresFixture postgres)
{
    private readonly string _reference = $"ref-{Guid.NewGuid():N}";

    private static CancellationToken Token => TestContext.Current.CancellationToken;

    [Fact]
    public async Task Order_IsCreatedReadAndUpdated()
    {
        await using var factory = new DatabaseFactory(postgres.ConnectionString);
        using var client = factory.CreateClient();
        using var created = await PostAsync(client);
        var order = JsonElement.Parse(await created.Content.ReadAsStringAsync(Token));
        uint version = order.GetProperty("version").GetUInt32();

        using var read = await client.GetAsync(created.Headers.Location, Token);
        using var updated = await PutAsync(client, created.Headers.Location!, version);
        using var stale = await PutAsync(client, created.Headers.Location!, version);

        Assert.Equal(HttpStatusCode.Created, created.StatusCode);
        Assert.Equal(order.GetRawText(), await read.Content.ReadAsStringAsync(Token));
        Assert.Equal(HttpStatusCode.OK, updated.StatusCode);
        Assert.Equal(HttpStatusCode.Conflict, stale.StatusCode);
    }

    [Fact]
    public async Task ParallelDuplicates_CreateOneOrder()
    {
        await using var factory = new DatabaseFactory(postgres.ConnectionString);
        using var client = factory.CreateClient();

        var responses = await Task.WhenAll(Enumerable.Range(0, 8).Select(_ => PostAsync(client)));

        Assert.Single(responses, response => response.StatusCode == HttpStatusCode.Created
            && !response.Headers.Contains("Idempotency-Replayed"));
        Assert.All(responses, response => Assert.True(
            response.StatusCode is HttpStatusCode.Created or HttpStatusCode.Conflict, response.StatusCode.ToString()));
        await using var db = postgres.CreateContext();
        Assert.Equal(1, await db.Orders.CountAsync(order => order.ExternalReference == _reference, Token));
    }

    [Fact]
    public async Task Readiness_FollowsTheDatabase()
    {
        await using var healthy = new DatabaseFactory(postgres.ConnectionString);
        await using var broken = new DatabaseFactory("Host=127.0.0.1;Port=1;Database=orders;Username=u;Password=p");
        using var healthyClient = healthy.CreateClient();
        using var brokenClient = broken.CreateClient();

        Assert.Equal(HttpStatusCode.OK, await ProbeAsync(healthyClient, "/readyz"));
        Assert.Equal(HttpStatusCode.ServiceUnavailable, await ProbeAsync(brokenClient, "/readyz"));
        Assert.Equal(HttpStatusCode.OK, await ProbeAsync(brokenClient, "/livez"));
    }

    /// <summary>
    /// A check that waits for the pool of the requests makes a busy replica fail, and
    /// a check that skips a full pool hides a dead database
    /// (platform/operations.md, Probes).
    /// </summary>
    [Fact]
    public async Task Readiness_IgnoresAFullPool_AndSeesADeadDatabaseBehindIt()
    {
        var target = new NpgsqlConnectionStringBuilder(postgres.ConnectionString);
        await using var proxy = new DatabaseProxy(target.Host!, target.Port);
        (target.Host, target.Port, target.MaxPoolSize) = ("127.0.0.1", proxy.Port, 2);
        await using var factory = new DatabaseFactory(target.ConnectionString);
        using var client = factory.CreateClient();
        await using var first = factory.Services.CreateAsyncScope();
        await using var second = factory.Services.CreateAsyncScope();
        await first.ServiceProvider.GetRequiredService<OrdersDbContext>().Database.OpenConnectionAsync(Token);
        await second.ServiceProvider.GetRequiredService<OrdersDbContext>().Database.OpenConnectionAsync(Token);

        var busy = await ProbeAsync(client, "/readyz");
        await proxy.CutAsync();
        await Task.Delay(TimeSpan.FromSeconds(2.1), Token); // The result is cached for two seconds.
        var dead = await ProbeAsync(client, "/readyz");

        Assert.Equal((HttpStatusCode.OK, HttpStatusCode.ServiceUnavailable), (busy, dead));
    }

    private static async Task<HttpStatusCode> ProbeAsync(HttpClient client, string path)
    {
        using var response = await client.GetAsync(new Uri(path, UriKind.Relative), Token);
        return response.StatusCode;
    }

    private static async Task<HttpResponseMessage> PutAsync(HttpClient client, Uri order, uint version)
    {
        using var content = Json($$"""{"quantity":9,"status":"confirmed","expectedVersion":{{version}}}""");
        return await client.PutAsync(order, content, Token);
    }

    private static StringContent Json(string body) => new(body, Encoding.UTF8, "application/json");

    private async Task<HttpResponseMessage> PostAsync(HttpClient client)
    {
        using var request = new HttpRequestMessage(HttpMethod.Post, "/orders");
        request.Headers.Add("Idempotency-Key", _reference);
        request.Content = Json($$"""
            {
              "externalReference": "{{_reference}}",
              "customerId": "cust-1",
              "quantity": 2,
              "total": { "amountMinor": 1999, "currency": "USD" }
            }
            """);
        return await client.SendAsync(request, Token);
    }

    private sealed class DatabaseFactory(string connectionString) : WebApplicationFactory<Program>
    {
        protected override void ConfigureWebHost(IWebHostBuilder builder)
            => builder.UseSetting("ConnectionStrings:Default", connectionString);
    }
}
