using Orders.Grpc.Core.Identity;
using Orders.Grpc.Core.Orders;

namespace Orders.Grpc.UnitTests.Fakes;

/// <summary>A slow store. Each list call waits for <see cref="Release"/> or for its token.</summary>
public sealed class WaitingOrderStore : IOrderStore
{
    private readonly TaskCompletionSource _entered = new(TaskCreationOptions.RunContinuationsAsynchronously);
    private readonly TaskCompletionSource _released = new(TaskCreationOptions.RunContinuationsAsynchronously);

    /// <summary>Completes when the first call is inside the store.</summary>
    public Task Entered => _entered.Task;

    public void Release() => _released.TrySetResult();

    public async Task<OrderPage> ListAsync(TenantId tenantId, OrderListQuery query, CancellationToken cancellationToken)
    {
        _entered.TrySetResult();
        await _released.Task.WaitAsync(cancellationToken);
        return new OrderPage([], null);
    }

    public Task AddAsync(Order order, CancellationToken cancellationToken) => throw new NotSupportedException();

    public Task<Order?> GetAsync(TenantId tenantId, OrderId id, CancellationToken cancellationToken)
        => throw new NotSupportedException();
}
