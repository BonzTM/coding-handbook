using Orders.Core.Identity;
using Orders.Core.Orders;

using Xunit;

namespace Orders.UnitTests.Domain;

public sealed class OrderTests
{
    private static readonly TenantId _tenant = new("tenant-a");
    private static readonly Money _total = new(1999, "USD");
    private static readonly DateTimeOffset _now = new(2026, 7, 1, 12, 0, 0, TimeSpan.Zero);

    [Fact]
    public void Create_ValidInput_SetsInvariantsFromBirth()
    {
        var order = Order.Create(_tenant, "ref-1", "cust-1", 3, _total, _now);

        Assert.NotEqual(Guid.Empty, order.Id.Value);
        Assert.Equal(_tenant, order.TenantId);
        Assert.Equal("ref-1", order.ExternalReference);
        Assert.Equal("cust-1", order.CustomerId);
        Assert.Equal(3, order.Quantity);
        Assert.Equal(_total, order.Total);
        Assert.Equal(OrderStatus.Pending, order.Status);
        Assert.Equal(_now, order.CreatedAt);
        Assert.Equal(_now, order.UpdatedAt);
    }

    [Theory]
    [InlineData("")]
    [InlineData("   ")]
    public void Create_BlankExternalReference_Throws(string reference)
    {
        Assert.ThrowsAny<ArgumentException>(() => Order.Create(_tenant, reference, "cust-1", 1, _total, _now));
    }

    [Fact]
    public void Create_ExternalReferenceOverMaxLength_Throws()
    {
        string reference = new('r', Order.MaxReferenceLength + 1);
        Assert.Throws<ArgumentOutOfRangeException>(() => Order.Create(_tenant, reference, "cust-1", 1, _total, _now));
    }

    [Theory]
    [InlineData(0)]
    [InlineData(-1)]
    [InlineData(Order.MaxQuantity + 1)]
    public void Create_QuantityOutOfRange_Throws(int quantity)
    {
        Assert.Throws<ArgumentOutOfRangeException>(() => Order.Create(_tenant, "ref-1", "cust-1", quantity, _total, _now));
    }

    [Fact]
    public void Amend_ValidInput_UpdatesQuantityStatusAndTimestamp()
    {
        var order = Order.Create(_tenant, "ref-1", "cust-1", 1, _total, _now);
        DateTimeOffset later = _now.AddMinutes(5);

        order.Amend(9, OrderStatus.Confirmed, later);

        Assert.Equal(9, order.Quantity);
        Assert.Equal(OrderStatus.Confirmed, order.Status);
        Assert.Equal(later, order.UpdatedAt);
        Assert.Equal(_now, order.CreatedAt); // creation time never moves
    }

    [Fact]
    public void Amend_UnknownStatus_Throws()
    {
        var order = Order.Create(_tenant, "ref-1", "cust-1", 1, _total, _now);
        Assert.Throws<ArgumentOutOfRangeException>(() => order.Amend(1, OrderStatus.Unknown, _now));
    }

    [Theory]
    [InlineData(OrderStatus.Shipped)]
    [InlineData(OrderStatus.Cancelled)]
    public void Amend_ClosedOrder_Throws(OrderStatus closed)
    {
        var order = Order.Create(_tenant, "ref-1", "cust-1", 1, _total, _now);
        order.Amend(1, closed, _now);

        Assert.Throws<OrderClosedException>(() => order.Amend(2, OrderStatus.Confirmed, _now));
    }

    [Theory]
    [InlineData(-1, "USD")]
    [InlineData(1, "usd")]
    [InlineData(1, "EURO")]
    public void Money_OutsideTheContract_Throws(long amount, string currency)
    {
        Assert.ThrowsAny<ArgumentException>(() => new Money(amount, currency));
    }

    [Fact]
    public void StatusNames_CoverEveryStatus_AndRoundTrip()
    {
        foreach (var status in Enum.GetValues<OrderStatus>().Where(value => value is not OrderStatus.Unknown))
        {
            Assert.True(OrderStatusNames.TryParse(status.ToName(), out var parsed));
            Assert.Equal(status, parsed);
            Assert.DoesNotContain(status.ToName(), char.IsUpper);
        }

        Assert.False(OrderStatusNames.TryParse("Pending", out _));
        Assert.False(OrderStatusNames.TryParse("1", out _));
    }
}
