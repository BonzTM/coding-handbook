namespace Orders.Core.Identity;

/// <summary>
/// The roles that the use cases check. The check is here and not only on the
/// route, so it holds for every transport.
/// </summary>
public static class OrderRoles
{
    public const string Reader = "orders.reader";
    public const string Writer = "orders.writer";
}
