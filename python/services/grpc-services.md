# gRPC Services

gRPC beside or in place of the HTTP adapter.

This handbook has no gRPC reference package. The layout, commands and signatures below passed the full gate in a trial on the reference service. Streaming, TLS and drain were not part of the trial. Prove them in your project.

## Default Approach

HTTP is the default. Use gRPC for internal calls that need streaming or a strict schema. See [the suite rules](../../platform/suite.md#calls-between-services). Start from [the reference service](../reference/exampleservice/): settings, authentication, telemetry, database and shutdown stay the same.

### Layout

```text
api/proto/orders/v1/orders.proto      # the contract
src/<app>/generated/orders/v1/        # generated, committed, never edited
src/<app>/api/grpc/server.py          # server, interceptors, health
src/<app>/api/grpc/orders.py          # one servicer for each proto service
```

### Packages

```bash
uv add --bounds exact grpcio grpcio-health-checking protobuf
uv add --dev --bounds exact grpcio-tools mypy-protobuf \
  types-grpcio types-grpcio-health-checking types-protobuf
```

`grpcio` ships no types, so the stub packages are necessary for strict mypy. Keep `grpcio`, `grpcio-tools` and `types-grpcio` on one version. Upgrade them together.

### Generation

Version the package and its directory from `v1`. Add this target to the `Makefile`. Buf needs an ADR.

```make
proto: ## Regenerate the protobuf modules.
	uv run python -m grpc_tools.protoc \
		-I<app>/generated=api/proto \
		--python_out=src --grpc_python_out=src --mypy_out=src --mypy_grpc_out=src \
		$$(find api/proto -name '*.proto')
```

WARNING: The mapping in `-I` is necessary. Without it, `orders_pb2_grpc.py` contains `from orders.v1 import orders_pb2`, which fails inside a package. gRPC documents this as a [custom package path](https://grpc.io/docs/languages/python/basics/#generating-client-and-server-code).

- Create an `__init__.py` in each generated directory once.
- Commit the output. CI runs `make proto` and then `git diff --exit-code`.

### Tool Settings

Add these to `pyproject.toml`. Do not widen them.

```toml
[tool.ruff]
extend-exclude = ["src/<app>/generated"]

[tool.ruff.lint.per-file-ignores]
"src/*/api/grpc/*.py" = ["N802"] # protobuf method names are CapWords

[tool.coverage.run]
omit = ["src/*/generated/*"]
```

### Servicer

A method parses the request, calls one use case and maps the result. It does not check roles, because the use case does.

```python
class OrderServicer(orders_pb2_grpc.OrderServiceServicer):
    @override
    async def GetOrder(
        self,
        request: orders_pb2.GetOrderRequest,
        context: grpc.aio.ServicerContext[orders_pb2.GetOrderRequest, orders_pb2.GetOrderResponse],
    ) -> orders_pb2.GetOrderResponse:
        try:
            order_id = OrderId(UUID(request.id))
        except ValueError:
            await context.abort(grpc.StatusCode.INVALID_ARGUMENT, "validation_failed")
        try:
            order = await self._orders.get(caller.get(), order_id)
        except tuple(_STATUS) as error:
            await context.abort(*_STATUS[type(error)])
        return orders_pb2.GetOrderResponse(id=str(order.id), sku=order.sku)
```

### Status Codes

Send the `code` of [the HTTP contract](../../platform/http-contract.md#errors) as the status message.

| Core exception | Status |
|---|---|
| request does not parse | `INVALID_ARGUMENT` |
| `InvalidTokenError` | `UNAUTHENTICATED` |
| `ForbiddenError` | `PERMISSION_DENIED` |
| `OrderNotFoundError` | `NOT_FOUND` |
| `IdempotencyInProgressError`, a version conflict | `ABORTED` |
| `IdempotencyMismatchError`, a broken domain rule | `FAILED_PRECONDITION` |
| capacity limit | `RESOURCE_EXHAUSTED` |
| an expired limit | `DEADLINE_EXCEEDED` |
| `DependencyUnavailableError` | `UNAVAILABLE`, but only when the caller can safely repeat the call. Clients retry this status. After a write with an unknown result, use `INTERNAL`. |
| anything else | `INTERNAL`, with fixed text |

If a client needs the failed fields, send the standard [error details](https://grpc.io/docs/guides/error/), not a private format.

### Interceptors

The authentication interceptor calls the same `TokenAuthenticator` as HTTP and puts the principal in a `ContextVar`. It lets only `/grpc.health.v1.Health/` through without a token.

```python
@override
async def intercept_service[Request, Response](
    self,
    continuation: Callable[
        [grpc.HandlerCallDetails], Awaitable[grpc.RpcMethodHandler[Request, Response] | None]
    ],
    handler_call_details: grpc.HandlerCallDetails,
) -> grpc.RpcMethodHandler[Request, Response] | None: ...
```

Return a handler that aborts with `UNAUTHENTICATED` when the token is invalid. Its kind, unary or streaming, must match the method. Put these interceptors outside it, because FastAPI sees and measures HTTP only:

- `aio_server_interceptor(tracer_provider=...)` of `opentelemetry-instrumentation-grpc` for spans. The package ships no types, so the call needs a narrow suppression.
- your own interceptor for one histogram, [`rpc.server.call.duration`](../../platform/operations.md#metrics) in seconds, with only `rpc.system.name`, `rpc.method` and `rpc.status_code`. gRPC answers HTTP 200 for almost every failure, so an HTTP metric does not show its errors. Wrap `handler.unary_unary`, and read `context.code()` after the call. The stubs type this handler as synchronous, so annotate it as `Any`.
- the request ID, the access record and unexpected errors.

They do the same work as [the HTTP middleware](http-services.md#middleware). An interceptor does not log a payload or read a request stream, because the servicer then misses the messages.

### Server Limits And Deadlines

- Set `maximum_concurrent_rpcs`. `grpcio` then [refuses a call](../../platform/operations.md#grpc) with `RESOURCE_EXHAUSTED`. Set the options `grpc.max_allowed_incoming_connections` and `grpc.max_receive_message_length`.
- Listen on [the shared gRPC port](../../platform/operations.md#ports).
- A client always sets a timeout. A server reads `context.time_remaining()` and passes the rest to its own calls. `time_remaining()` is `None` when the caller set no deadline. Run the call in `asyncio.timeout()` with the shorter of the two limits, and abort with `DEADLINE_EXCEEDED` on `TimeoutError`.
- When a call is cancelled, stop the work that it started. Do not swallow `CancelledError` or the exception of `context.abort()`.

### TLS

The mesh or the edge owns TLS. A server that callers reach directly uses server credentials and stops the start when they are missing. Never fall back to plain text. A mesh identity does not replace the token of the caller.

### Health And Shutdown

Register `grpc.health.v1.Health`. It gives [the same answer as `/readyz`](../../platform/operations.md#grpc). A small owned task sets the status from `Readiness.is_ready()` once each second, so it is `NOT_SERVING` at start, before the signing keys are loaded and in an outage. Set `NOT_SERVING` at once when the drain begins. Then wait for the drain delay, then call `server.stop(grace)` with [the in-flight budget](../../platform/operations.md#deadlines). Kubernetes has a native gRPC probe.

Enable reflection only on a listener that untrusted callers cannot reach.

## Common Mistakes And Forbidden Patterns

- A generated file that someone edited, or that CI does not regenerate.
- A field number that is reused or renumbered.
- An exception message in a status.
- A client call without a timeout.
- A test that calls the servicer method directly. It proves no serialization and no interceptor.

## Verification And Proof

```bash
make proto && git diff --exit-code src
uv run pytest tests/unit/api/grpc
make verify
```

Start the real server on `127.0.0.1:0` and call it through a channel. Test success, not found, another tenant, no token, a missing role, an outage, a call over the limit, a deadline of the client and one of the server and cancellation. Call the built image once with `grpcurl`.

Related: [contracts and compatibility](../foundations/contracts-and-compatibility.md), [add gRPC method](../recipes/add-grpc-method.md).
