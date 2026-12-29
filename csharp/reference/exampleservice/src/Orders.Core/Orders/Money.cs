namespace Orders.Core.Orders;

/// <summary>
/// An amount in the minor unit of an ISO 4217 currency, for example 1999 for
/// 19.99 USD (platform/http-contract.md, JSON). An integer cannot lose a cent
/// to rounding in any language that reads it.
/// </summary>
public sealed record Money
{
    public const int CurrencyLength = 3;

    public Money(long amountMinor, string currency)
    {
        ArgumentOutOfRangeException.ThrowIfNegative(amountMinor);
        ArgumentNullException.ThrowIfNull(currency);
        if (currency.Length != CurrencyLength || !currency.All(char.IsAsciiLetterUpper))
        {
            throw new ArgumentException("A currency is three uppercase letters.", nameof(currency));
        }

        AmountMinor = amountMinor;
        Currency = currency;
    }

    public long AmountMinor { get; }

    public string Currency { get; }
}
