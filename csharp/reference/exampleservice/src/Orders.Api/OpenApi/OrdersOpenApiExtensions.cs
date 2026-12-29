using System.Text.Json.Nodes;

using Microsoft.AspNetCore.OpenApi;
using Microsoft.OpenApi;

using Orders.Api.Idempotency;
using Orders.Core.Orders;

namespace Orders.Api.OpenApi;

/// <summary>
/// The OpenAPI document (csharp/services/http-services.md, OpenAPI). The
/// transformers add what the framework cannot see: the wire format of the custom
/// converters, the required values, the bearer token and the idempotency key.
/// </summary>
internal static class OrdersOpenApiExtensions
{
    private const string BearerScheme = "bearer";

    public static IServiceCollection AddOrdersOpenApi(this IServiceCollection services)
        => services.AddOpenApi(options =>
        {
            options.OpenApiVersion = OpenApiSpecVersion.OpenApi3_1;
            options.AddSchemaTransformer(DescribeWireFormat);
            options.AddOperationTransformer(RequireIdempotencyKey);
            options.AddDocumentTransformer(CompleteDocument);
        });

    private static Task DescribeWireFormat(
        OpenApiSchema schema, OpenApiSchemaTransformerContext context, CancellationToken cancellationToken)
    {
        var type = Nullable.GetUnderlyingType(context.JsonTypeInfo.Type) ?? context.JsonTypeInfo.Type;
        if (type == typeof(DateTimeOffset))
        {
            schema.Type = JsonSchemaType.String;
        }
        else if (type == typeof(OrderStatus))
        {
            schema.Type = JsonSchemaType.String;
            schema.Description = "The state of the order.";
            schema.Enum =
            [
                .. Enum.GetValues<OrderStatus>()
                    .Where(status => status is not OrderStatus.Unknown)
                    .Select(status => (JsonNode)status.ToName()),
            ];
        }
        else if (!type.Name.EndsWith("Request", StringComparison.Ordinal))
        {
            // A client must ignore a property that it does not know.
            schema.AdditionalPropertiesAllowed = true;
        }

        return Task.CompletedTask;
    }

    private static Task RequireIdempotencyKey(
        OpenApiOperation operation, OpenApiOperationTransformerContext context, CancellationToken cancellationToken)
    {
        foreach (var parameter in (operation.Parameters ?? []).OfType<OpenApiParameter>())
        {
            if (parameter.Name == IdempotencyKey.HeaderName)
            {
                parameter.Required = true;
                parameter.Description = "A new value for each write. A retry of the same write repeats it.";
            }
        }

        return Task.CompletedTask;
    }

    private static Task CompleteDocument(
        OpenApiDocument document, OpenApiDocumentTransformerContext context, CancellationToken cancellationToken)
    {
        document.Info = new OpenApiInfo { Title = "Orders", Version = "1" };
        document.Servers = []; // Each environment has its own address.
        document.Components ??= new OpenApiComponents();
        foreach (var schema in (document.Components.Schemas?.Values ?? []).OfType<OpenApiSchema>())
        {
            RemoveNullFromRequired(schema);
        }

        document.AddComponent<IOpenApiSecurityScheme>(
            BearerScheme,
            new OpenApiSecurityScheme { Type = SecuritySchemeType.Http, Scheme = "bearer", BearerFormat = "JWT" });
        document.Security =
        [
            new OpenApiSecurityRequirement { [new OpenApiSecuritySchemeReference(BearerScheme, document)] = [] },
        ];
        return Task.CompletedTask;
    }

    /// <summary>
    /// A request DTO is nullable only so that validation can name a missing field.
    /// A response keeps null, because there it means "known to be empty".
    /// </summary>
    private static void RemoveNullFromRequired(OpenApiSchema schema)
    {
        if (schema.AdditionalPropertiesAllowed || schema.Properties is null)
        {
            return;
        }

        foreach (string name in schema.Required ?? new HashSet<string>(StringComparer.Ordinal))
        {
            var property = schema.Properties[name];
            if (property.OneOf?.FirstOrDefault(option => option.Type != JsonSchemaType.Null) is { } reference)
            {
                schema.Properties[name] = reference;
            }
            else if (property is OpenApiSchema { Type: { } type } inline)
            {
                inline.Type = type & ~JsonSchemaType.Null;
            }
        }
    }
}
