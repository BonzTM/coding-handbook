using System.ComponentModel.DataAnnotations;

namespace Orders.Api.Contracts;

/// <summary>An amount in the minor unit of an ISO 4217 currency, for example 1999 for 19.99 USD.</summary>
public sealed record MoneyRequest
{
    // The largest integer that every JSON client reads without loss (2^53 - 1).
    private const long MaxAmount = 9_007_199_254_740_991;

    [Required(ErrorMessage = "required: Send the amount in the minor unit.")]
    [Range(0, MaxAmount, ErrorMessage = "out_of_range: The amount must be 0 or more.")]
    public long? AmountMinor { get; init; }

    [Required(ErrorMessage = "required: Send the currency.")]
    [RegularExpression("^[A-Z]{3}$", ErrorMessage = "invalid_format: The currency must be three uppercase letters.")]
    public string? Currency { get; init; }
}

/// <summary>An amount in the minor unit of an ISO 4217 currency, for example 1999 for 19.99 USD.</summary>
internal sealed record MoneyResponse(long AmountMinor, string Currency);
