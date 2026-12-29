using System.Globalization;
using System.Security.Claims;
using System.Text.Json;

using Microsoft.AspNetCore.Http.HttpResults;
using Microsoft.AspNetCore.Mvc;

using Orders.Api.Auth;
using Orders.Api.Contracts;
using Orders.Api.Errors;
using Orders.Api.Idempotency;
using Orders.Api.RateLimiting;
using Orders.Api.Telemetry;
using Orders.Core.Idempotency;
using Orders.Core.Orders;

namespace Orders.Api.Endpoints;

/// <summary>
/// The orders resource (csharp/services/http-services.md). A handler binds, calls
/// one use case and maps the result. Domain failures are exceptions that
/// <see cref="ProblemExceptionHandler"/> maps.
/// </summary>
internal static class OrderEndpoints
{
    private const string CreateOperation = "orders.create";
    private const string Collection = "/orders";
    private const string InProgressRetrySeconds = "1";

    public static IEndpointRouteBuilder MapOrderEndpoints(this IEndpointRouteBuilder routes)
    {
        ArgumentNullException.ThrowIfNull(routes);
        // Each route is complete, because a group prefix would put "/orders/" into
        // the logs and metrics of the collection.
        var group = routes.MapGroup(string.Empty)
            .WithTags("Orders")
            .RequireRateLimiting(OrdersRateLimitingExtensions.PerClientPolicy)
            .WithProblems(400, 401, 403, 429, 500, 503, 504);

        group.MapPost(Collection, CreateOrder)
            .WithName("CreateOrder")
            .RequireAuthorization(OrdersPolicies.Write)
            .Produces<OrderResponse>(StatusCodes.Status201Created)
            .WithProblems(409, 413, 415, 422);
        group.MapGet(Collection, ListOrders)
            .WithName("ListOrders")
            .RequireAuthorization(OrdersPolicies.Read);
        group.MapGet("/orders/{id:guid}", GetOrder)
            .WithName("GetOrder")
            .RequireAuthorization(OrdersPolicies.Read)
            .WithProblems(404);
        group.MapPut("/orders/{id:guid}", UpdateOrder)
            .WithName("UpdateOrder")
            .RequireAuthorization(OrdersPolicies.Write)
            .WithProblems(404, 409, 413, 415, 422);
        group.MapDelete("/orders/{id:guid}", DeleteOrder)
            .WithName("DeleteOrder")
            .RequireAuthorization(OrdersPolicies.Write)
            .WithProblems(404);
        return routes;
    }

    private static async Task<Results<StoredResponseResult, ProblemHttpResult>> CreateOrder(
        CreateOrderRequest request,
        [FromHeader(Name = IdempotencyKey.HeaderName)] string? idempotencyKey,
        HttpContext http,
        OrderService orders,
        IIdempotencyRunner idempotency,
        OrdersMetrics metrics,
        AuditLogger audit,
        CancellationToken cancellationToken)
    {
        if (!IdempotencyKey.IsWellFormed(idempotencyKey))
        {
            return TypedResults.Problem(ProblemKinds.IdempotencyKeyInvalid.ToProblemDetails());
        }

        var caller = http.User.RequiredCaller();
        var outcome = await audit.TrackAsync(http, caller, CreateOperation, Collection, () => idempotency.RunAsync(
            new IdempotencyScope(caller, CreateOperation, idempotencyKey),
            IdempotencyKey.Fingerprint(http.Request, request, OrdersJsonContext.Default.CreateOrderRequest),
            async token => Created(await orders.CreateAsync(caller, request.ToDomain(), token)),
            cancellationToken));
        if (outcome is IdempotencyResult.Executed { Response.Location: { } location })
        {
            // After the commit. Inside the operation, a retried transaction would
            // record the same order twice.
            metrics.OrderCreated();
            audit.Changed(http, caller, CreateOperation, location);
        }

        return ToResult(outcome, http, metrics);
    }

    private static async Task<Ok<OrderResponse>> GetOrder(
        Guid id, ClaimsPrincipal user, OrderService orders, CancellationToken cancellationToken)
    {
        var order = await orders.GetAsync(user.RequiredCaller(), new OrderId(id), cancellationToken);
        return TypedResults.Ok(order.ToResponse());
    }

    private static async Task<Results<Ok<OrderListResponse>, ProblemHttpResult>> ListOrders(
        int? pageSize, string? cursor, ClaimsPrincipal user, OrderService orders, CancellationToken cancellationToken)
    {
        if (pageSize < 1)
        {
            return Invalid(nameof(pageSize), "out_of_range: The page size must be 1 or more.");
        }

        OrderCursor? after = null;
        if (!string.IsNullOrEmpty(cursor))
        {
            if (!OrderCursor.TryDecode(cursor, out var decoded))
            {
                return Invalid(nameof(cursor), "invalid_format: Send the nextCursor of the previous page.");
            }

            after = decoded;
        }

        var page = await orders.ListAsync(
            user.RequiredCaller(), new OrderListQuery(pageSize, after), cancellationToken);
        return TypedResults.Ok(page.ToResponse());
    }

    private static async Task<Ok<OrderResponse>> UpdateOrder(
        Guid id,
        UpdateOrderRequest request,
        HttpContext http,
        OrderService orders,
        AuditLogger audit,
        CancellationToken cancellationToken)
    {
        const string Operation = "orders.amend";
        var caller = http.User.RequiredCaller();
        string resource = Location(new OrderId(id));
        var order = await audit.TrackAsync(http, caller, Operation, resource, () => orders.AmendAsync(
            caller,
            new OrderId(id),
            request.ExpectedVersion!.Value,
            request.Quantity!.Value,
            request.Status!.Value,
            cancellationToken));
        audit.Changed(http, caller, Operation, resource);
        return TypedResults.Ok(order.ToResponse());
    }

    private static async Task<NoContent> DeleteOrder(
        Guid id, HttpContext http, OrderService orders, AuditLogger audit, CancellationToken cancellationToken)
    {
        const string Operation = "orders.delete";
        var caller = http.User.RequiredCaller();
        var orderId = new OrderId(id);
        await audit.TrackAsync(http, caller, Operation, Location(orderId), async () =>
        {
            await orders.DeleteAsync(caller, orderId, cancellationToken);
            return true;
        });
        audit.Changed(http, caller, Operation, Location(orderId));
        return TypedResults.NoContent();
    }

    private static StoredResponse Created(Order order) => new(
        StatusCodes.Status201Created,
        "application/json; charset=utf-8",
        JsonSerializer.SerializeToUtf8Bytes(order.ToResponse(), OrdersJsonContext.Default.OrderResponse),
        Location(order.Id));

    private static Results<StoredResponseResult, ProblemHttpResult> ToResult(
        IdempotencyResult outcome, HttpContext http, OrdersMetrics metrics)
    {
        switch (outcome)
        {
            case IdempotencyResult.Executed executed:
                return new StoredResponseResult(executed.Response, replayed: false);
            case IdempotencyResult.Replayed replayed:
                metrics.IdempotentReplay();
                return new StoredResponseResult(replayed.Response, replayed: true);
            case IdempotencyResult.InProgress:
                http.Response.Headers.RetryAfter = InProgressRetrySeconds;
                return TypedResults.Problem(ProblemKinds.IdempotencyInProgress.ToProblemDetails());
            case IdempotencyResult.KeyReused:
                return TypedResults.Problem(ProblemKinds.IdempotencyKeyReused.ToProblemDetails());
            default:
                throw new System.Diagnostics.UnreachableException();
        }
    }

    private static string Location(OrderId id) => string.Create(CultureInfo.InvariantCulture, $"/orders/{id}");

    private static ProblemHttpResult Invalid(string field, string error)
        => TypedResults.Problem(new HttpValidationProblemDetails(
            new Dictionary<string, string[]>(StringComparer.Ordinal) { [field] = [error] }));

    /// <summary>Documents the error responses in the OpenAPI document.</summary>
    private static TBuilder WithProblems<TBuilder>(this TBuilder builder, params int[] statuses)
        where TBuilder : IEndpointConventionBuilder
    {
        foreach (int status in statuses)
        {
            builder.WithMetadata(new ProducesResponseTypeMetadata(
                status, typeof(ProblemResponse), ["application/problem+json"]));
        }

        return builder;
    }
}
