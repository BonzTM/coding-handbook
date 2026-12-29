using Orders.Core.Identity;

namespace Orders.Core.Orders;

/// <summary>
/// The use cases of the orders resource. Each one checks the caller's role and
/// takes the tenant from the caller, so both rules hold for every transport
/// (platform/security.md, Claims And Roles). Core never logs; the host decides
/// what is worth a record.
/// </summary>
public sealed class OrderService(IOrderRepository repository, TimeProvider time)
{
    /// <exception cref="PermissionDeniedException">The caller is not a writer.</exception>
    /// <exception cref="DuplicateOrderException">The tenant already uses this reference.</exception>
    public async Task<Order> CreateAsync(
        CallerPrincipal caller, NewOrder input, CancellationToken cancellationToken)
    {
        ArgumentNullException.ThrowIfNull(input);
        Require(caller, OrderRoles.Writer);
        var order = Order.Create(
            caller.Tenant, input.ExternalReference, input.CustomerId, input.Quantity, input.Total, Now());
        await repository.AddAsync(order, cancellationToken).ConfigureAwait(false);
        return order;
    }

    /// <exception cref="PermissionDeniedException">The caller is not a reader.</exception>
    /// <exception cref="OrderNotFoundException">No such order for this tenant.</exception>
    public async Task<Order> GetAsync(CallerPrincipal caller, OrderId id, CancellationToken cancellationToken)
    {
        Require(caller, OrderRoles.Reader);
        return await FindAsync(caller.Tenant, id, cancellationToken).ConfigureAwait(false);
    }

    /// <exception cref="PermissionDeniedException">The caller is not a reader.</exception>
    public Task<OrderPage> ListAsync(
        CallerPrincipal caller, OrderListQuery query, CancellationToken cancellationToken)
    {
        Require(caller, OrderRoles.Reader);
        return repository.ListAsync(caller.Tenant, query, cancellationToken);
    }

    /// <exception cref="PermissionDeniedException">The caller is not a writer.</exception>
    /// <exception cref="OrderNotFoundException">No such order for this tenant.</exception>
    /// <exception cref="OrderClosedException">The order is shipped or cancelled.</exception>
    /// <exception cref="OrderVersionConflictException">The order changed since it was read.</exception>
    public async Task<Order> AmendAsync(
        CallerPrincipal caller,
        OrderId id,
        uint expectedVersion,
        int quantity,
        OrderStatus status,
        CancellationToken cancellationToken)
    {
        Require(caller, OrderRoles.Writer);
        var order = await FindAsync(caller.Tenant, id, cancellationToken).ConfigureAwait(false);
        if (order.Version != expectedVersion)
        {
            // An early answer. The database's concurrency token stays the
            // authority inside UpdateAsync.
            throw new OrderVersionConflictException(id);
        }

        order.Amend(quantity, status, Now());
        return await repository.UpdateAsync(order, expectedVersion, cancellationToken).ConfigureAwait(false);
    }

    /// <exception cref="PermissionDeniedException">The caller is not a writer.</exception>
    /// <exception cref="OrderNotFoundException">No such order for this tenant.</exception>
    public async Task DeleteAsync(CallerPrincipal caller, OrderId id, CancellationToken cancellationToken)
    {
        Require(caller, OrderRoles.Writer);
        bool deleted = await repository.DeleteAsync(caller.Tenant, id, cancellationToken).ConfigureAwait(false);
        if (!deleted)
        {
            throw new OrderNotFoundException(id);
        }
    }

    private static void Require(CallerPrincipal caller, string role)
    {
        ArgumentNullException.ThrowIfNull(caller);
        if (!caller.HasRole(role))
        {
            throw new PermissionDeniedException(caller.Subject, role);
        }
    }

    private async Task<Order> FindAsync(TenantId tenant, OrderId id, CancellationToken cancellationToken)
        => await repository.GetAsync(tenant, id, cancellationToken).ConfigureAwait(false)
            ?? throw new OrderNotFoundException(id);

    /// <summary>
    /// PostgreSQL stores microseconds. A finer value would make the create
    /// response differ from every later read.
    /// </summary>
    private DateTimeOffset Now()
    {
        var now = time.GetUtcNow();
        return now.AddTicks(-(now.Ticks % TimeSpan.TicksPerMicrosecond));
    }
}
