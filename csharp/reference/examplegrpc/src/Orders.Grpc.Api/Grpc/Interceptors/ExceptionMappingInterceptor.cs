using Grpc.Core;
using Grpc.Core.Interceptors;

using Orders.Grpc.Api.Telemetry;
using Orders.Grpc.Core.Identity;

namespace Orders.Grpc.Api.Grpc.Interceptors;

/// <summary>
/// Maps every exception to a status (csharp/services/grpc-services.md). Known
/// domain exceptions map through <see cref="GrpcErrorMapping"/>. Anything else
/// is logged once with its stack and becomes a generic INTERNAL. An interceptor
/// sees only the call types that it overrides, so this class overrides all four
/// and InterceptorCoverageTests fails if one is missing.
/// </summary>
internal sealed partial class ExceptionMappingInterceptor(
    AuditLogger audit, ILogger<ExceptionMappingInterceptor> logger) : Interceptor
{
    public override async Task<TResponse> UnaryServerHandler<TRequest, TResponse>(
        TRequest request,
        ServerCallContext context,
        UnaryServerMethod<TRequest, TResponse> continuation)
    {
        ArgumentNullException.ThrowIfNull(continuation);
        try
        {
            return await continuation(request, context).ConfigureAwait(false);
        }
        catch (Exception exception) when (exception is not RpcException)
        {
            throw ToRpcException(exception, context);
        }
    }

    public override async Task<TResponse> ClientStreamingServerHandler<TRequest, TResponse>(
        IAsyncStreamReader<TRequest> requestStream,
        ServerCallContext context,
        ClientStreamingServerMethod<TRequest, TResponse> continuation)
    {
        ArgumentNullException.ThrowIfNull(continuation);
        try
        {
            return await continuation(requestStream, context).ConfigureAwait(false);
        }
        catch (Exception exception) when (exception is not RpcException)
        {
            throw ToRpcException(exception, context);
        }
    }

    public override async Task ServerStreamingServerHandler<TRequest, TResponse>(
        TRequest request,
        IServerStreamWriter<TResponse> responseStream,
        ServerCallContext context,
        ServerStreamingServerMethod<TRequest, TResponse> continuation)
    {
        ArgumentNullException.ThrowIfNull(continuation);
        try
        {
            await continuation(request, responseStream, context).ConfigureAwait(false);
        }
        catch (Exception exception) when (exception is not RpcException)
        {
            throw ToRpcException(exception, context);
        }
    }

    public override async Task DuplexStreamingServerHandler<TRequest, TResponse>(
        IAsyncStreamReader<TRequest> requestStream,
        IServerStreamWriter<TResponse> responseStream,
        ServerCallContext context,
        DuplexStreamingServerMethod<TRequest, TResponse> continuation)
    {
        ArgumentNullException.ThrowIfNull(continuation);
        try
        {
            await continuation(requestStream, responseStream, context).ConfigureAwait(false);
        }
        catch (Exception exception) when (exception is not RpcException)
        {
            throw ToRpcException(exception, context);
        }
    }

    private RpcException ToRpcException(Exception exception, ServerCallContext context)
    {
        if (exception is OperationCanceledException)
        {
            // The call token fires for a client cancellation and for the client's
            // own deadline. Any other cancellation is the server-side ceiling
            // (RpcDeadlineGuard).
            return context.CancellationToken.IsCancellationRequested
                ? new RpcException(new Status(StatusCode.Cancelled, "call cancelled"))
                : new RpcException(new Status(
                    StatusCode.DeadlineExceeded, "server-side maximum RPC duration exceeded"));
        }

        if (exception is PermissionDeniedException)
        {
            audit.AuthorizationDenied(context.GetHttpContext());
        }

        if (GrpcErrorMapping.Map(exception) is { } mapped)
        {
            return mapped;
        }

        LogUnexpected(exception);
        return new RpcException(new Status(StatusCode.Internal, "internal error"));
    }

    [LoggerMessage(Level = LogLevel.Error, Message = "unhandled exception")]
    private partial void LogUnexpected(Exception exception);
}
