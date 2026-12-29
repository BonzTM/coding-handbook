using Orders.Core.Orders;

using Xunit;

namespace Orders.UnitTests.Domain;

public sealed class OrderListQueryTests
{
    [Theory]
    [InlineData(null, OrderListQuery.DefaultPageSize)] // absent -> default
    [InlineData(1, 1)]
    [InlineData(100, 100)]
    [InlineData(101, OrderListQuery.MaxPageSize)] // clamped, never honored raw
    [InlineData(int.MaxValue, OrderListQuery.MaxPageSize)]
    public void Constructor_ClampsPageSizeServerSide(int? requested, int expected)
    {
        Assert.Equal(expected, new OrderListQuery(requested, null).PageSize);
    }

    [Theory]
    [InlineData(0)]
    [InlineData(-5)]
    public void Constructor_SizeBelowOne_Throws(int requested)
    {
        Assert.Throws<ArgumentOutOfRangeException>(() => new OrderListQuery(requested, null));
    }
}
