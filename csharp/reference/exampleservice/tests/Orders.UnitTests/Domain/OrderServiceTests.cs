using Microsoft.Extensions.Time.Testing;

using Orders.Core.Identity;
using Orders.Core.Orders;
using Orders.UnitTests.Fakes;

using Xunit;

namespace Orders.UnitTests.Domain;

/// <summary>
/// Domain-service rules against the in-memory fake repository and a
/// FakeTimeProvider - no clock, no database, fully deterministic
/// (csharp/foundations/time.md, csharp/quality/testing.md).
/// </summary>
public sealed class OrderServiceTests
{
    private static readonly CallerPrincipal _tenantA = Caller("tenant-a");
    private static readonly CallerPrincipal _tenantB = Caller("tenant-b");
    private static readonly DateTimeOffset _start = new(2026, 7, 1, 12, 0, 0, TimeSpan.Zero);

    private readonly FakeTimeProvider _time = new(_start);
    private readonly InMemoryOrderRepository _repository = new();
    private readonly OrderService _service;

    public OrderServiceTests()
    {
        _service = new OrderService(_repository, _time);
    }

    [Fact]
    public async Task CreateAsync_StampsTimestampsFromInjectedClock()
    {
        _time.Advance(TimeSpan.FromMinutes(7));

        Order order = await _service.CreateAsync(
            _tenantA, New("ref-1", 2), TestContext.Current.CancellationToken);

        Assert.Equal(_start + TimeSpan.FromMinutes(7), order.CreatedAt);
        Assert.Equal(order.CreatedAt, order.UpdatedAt);
    }

    [Fact]
    public async Task CreateAsync_DuplicateExternalReference_Throws()
    {
        await _service.CreateAsync(
            _tenantA, New("ref-1", 1), TestContext.Current.CancellationToken);

        await Assert.ThrowsAsync<DuplicateOrderException>(() =>
            _service.CreateAsync(
            _tenantA, New("ref-1", 2), TestContext.Current.CancellationToken));
    }

    [Fact]
    public async Task CreateAsync_SameReferenceDifferentTenant_Succeeds()
    {
        await _service.CreateAsync(
            _tenantA, New("ref-1", 1), TestContext.Current.CancellationToken);

        Order other = await _service.CreateAsync(
            _tenantB, New("ref-1", 1), TestContext.Current.CancellationToken);

        Assert.Equal(_tenantB.Tenant, other.TenantId);
    }

    [Fact]
    public async Task GetAsync_UnknownOrder_ThrowsNotFound()
    {
        await Assert.ThrowsAsync<OrderNotFoundException>(() =>
            _service.GetAsync(_tenantA, OrderId.New(), TestContext.Current.CancellationToken));
    }

    [Fact]
    public async Task GetAsync_CrossTenant_IsIndistinguishableFromNotFound()
    {
        Order order = await _service.CreateAsync(
            _tenantA, New("ref-1", 1), TestContext.Current.CancellationToken);

        await Assert.ThrowsAsync<OrderNotFoundException>(() =>
            _service.GetAsync(_tenantB, order.Id, TestContext.Current.CancellationToken));
    }

    [Fact]
    public async Task ListAsync_PagesThroughAllOrdersWithoutOverlap()
    {
        for (int i = 0; i < 5; i++)
        {
            _time.Advance(TimeSpan.FromSeconds(1)); // distinct CreatedAt per order
            await _service.CreateAsync(
            _tenantA, New($"ref-{i}", 1), TestContext.Current.CancellationToken);
        }

        OrderPage first = await _service.ListAsync(
            _tenantA, new OrderListQuery(2, null), TestContext.Current.CancellationToken);
        Assert.Equal(2, first.Items.Count);
        Assert.NotNull(first.NextCursor);

        Assert.True(OrderCursor.TryDecode(first.NextCursor, out OrderCursor cursor));
        OrderPage second = await _service.ListAsync(
            _tenantA, new OrderListQuery(2, cursor), TestContext.Current.CancellationToken);
        Assert.Equal(2, second.Items.Count);
        Assert.NotNull(second.NextCursor);

        Assert.True(OrderCursor.TryDecode(second.NextCursor, out cursor));
        OrderPage third = await _service.ListAsync(
            _tenantA, new OrderListQuery(2, cursor), TestContext.Current.CancellationToken);
        Assert.Single(third.Items);
        Assert.Null(third.NextCursor); // last page

        string[] seen =
        [
            .. first.Items.Select(o => o.ExternalReference),
            .. second.Items.Select(o => o.ExternalReference),
            .. third.Items.Select(o => o.ExternalReference),
        ];
        Assert.Equal(["ref-0", "ref-1", "ref-2", "ref-3", "ref-4"], seen);
    }

    [Fact]
    public async Task ListAsync_IsTenantScoped()
    {
        await _service.CreateAsync(
            _tenantA, New("ref-a", 1), TestContext.Current.CancellationToken);
        await _service.CreateAsync(
            _tenantB, New("ref-b", 1), TestContext.Current.CancellationToken);

        OrderPage page = await _service.ListAsync(
            _tenantA, new OrderListQuery(null, null), TestContext.Current.CancellationToken);

        Order item = Assert.Single(page.Items);
        Assert.Equal("ref-a", item.ExternalReference);
    }

    [Fact]
    public async Task AmendAsync_UpdatesFieldsAndTimestamp()
    {
        Order created = await _service.CreateAsync(
            _tenantA, New("ref-1", 1), TestContext.Current.CancellationToken);
        _time.Advance(TimeSpan.FromMinutes(1));

        Order amended = await _service.AmendAsync(
            _tenantA, created.Id, created.Version, 5, OrderStatus.Confirmed,
            TestContext.Current.CancellationToken);

        Assert.Equal(5, amended.Quantity);
        Assert.Equal(OrderStatus.Confirmed, amended.Status);
        Assert.Equal(_start + TimeSpan.FromMinutes(1), amended.UpdatedAt);
    }

    [Fact]
    public async Task AmendAsync_StaleVersion_ThrowsVersionConflict()
    {
        Order created = await _service.CreateAsync(
            _tenantA, New("ref-1", 1), TestContext.Current.CancellationToken);

        await Assert.ThrowsAsync<OrderVersionConflictException>(() =>
            _service.AmendAsync(
                _tenantA, created.Id, created.Version + 1, 5, OrderStatus.Confirmed,
                TestContext.Current.CancellationToken));
    }

    [Fact]
    public async Task DeleteAsync_RemovesOrder()
    {
        Order created = await _service.CreateAsync(
            _tenantA, New("ref-1", 1), TestContext.Current.CancellationToken);

        await _service.DeleteAsync(_tenantA, created.Id, TestContext.Current.CancellationToken);

        await Assert.ThrowsAsync<OrderNotFoundException>(() =>
            _service.GetAsync(_tenantA, created.Id, TestContext.Current.CancellationToken));
    }

    [Fact]
    public async Task DeleteAsync_UnknownOrder_ThrowsNotFound()
    {
        await Assert.ThrowsAsync<OrderNotFoundException>(() =>
            _service.DeleteAsync(_tenantA, OrderId.New(), TestContext.Current.CancellationToken));
    }

    [Fact]
    public async Task EveryUseCase_ChecksTheRole()
    {
        var token = TestContext.Current.CancellationToken;
        var reader = Caller("tenant-a", OrderRoles.Reader);
        var writer = Caller("tenant-a", OrderRoles.Writer);
        var id = OrderId.New();

        await Assert.ThrowsAsync<PermissionDeniedException>(() => _service.CreateAsync(reader, New("ref-1"), token));
        await Assert.ThrowsAsync<PermissionDeniedException>(() => _service.DeleteAsync(reader, id, token));
        await Assert.ThrowsAsync<PermissionDeniedException>(
            () => _service.AmendAsync(reader, id, 0, 1, OrderStatus.Confirmed, token));
        await Assert.ThrowsAsync<PermissionDeniedException>(() => _service.GetAsync(writer, id, token));
        await Assert.ThrowsAsync<PermissionDeniedException>(
            () => _service.ListAsync(writer, new OrderListQuery(null, null), token));
    }

    [Fact]
    public async Task CreateAsync_KeepsThePrecisionOfTheDatabase()
    {
        _time.Advance(TimeSpan.FromTicks(7));

        var order = await _service.CreateAsync(_tenantA, New("ref-1"), TestContext.Current.CancellationToken);

        Assert.Equal(_start, order.CreatedAt);
    }

    private static CallerPrincipal Caller(string tenant, params string[] roles)
        => new("user-1", new TenantId(tenant), roles is [] ? [OrderRoles.Reader, OrderRoles.Writer] : roles);

    private static NewOrder New(string reference, int quantity = 1)
        => new(reference, "cust-1", quantity, new Money(1999, "USD"));
}
