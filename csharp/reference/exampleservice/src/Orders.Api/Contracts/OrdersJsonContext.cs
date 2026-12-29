using System.Text.Json;
using System.Text.Json.Serialization;

using Orders.Api.Json;

namespace Orders.Api.Contracts;

/// <summary>
/// The closed set of wire types and the only JSON options of the service
/// (csharp/foundations/serialization.md). A server rejects unknown properties
/// (platform/http-contract.md, Unknown Properties).
/// </summary>
[JsonSourceGenerationOptions(
    PropertyNamingPolicy = JsonKnownNamingPolicy.CamelCase,
    UnmappedMemberHandling = JsonUnmappedMemberHandling.Disallow,
    Converters = [typeof(OrderStatusConverter), typeof(UtcTimestampConverter)])]
[JsonSerializable(typeof(CreateOrderRequest))]
[JsonSerializable(typeof(UpdateOrderRequest))]
[JsonSerializable(typeof(OrderResponse))]
[JsonSerializable(typeof(OrderListResponse))]
[JsonSerializable(typeof(ProblemResponse))]
internal sealed partial class OrdersJsonContext : JsonSerializerContext
{
    /// <summary>
    /// Gives the framework's options the same rules. A context that is only a
    /// resolver does not bring its own options, and the web defaults accept
    /// unknown properties and numbers in quotes.
    /// </summary>
    public static void Apply(JsonSerializerOptions options)
    {
        ArgumentNullException.ThrowIfNull(options);
        var rules = Default.Options;
        options.TypeInfoResolverChain.Insert(0, Default);
        options.UnmappedMemberHandling = rules.UnmappedMemberHandling;
        options.NumberHandling = rules.NumberHandling;
        options.PropertyNameCaseInsensitive = rules.PropertyNameCaseInsensitive;
        foreach (var converter in rules.Converters)
        {
            options.Converters.Add(converter);
        }
    }
}
