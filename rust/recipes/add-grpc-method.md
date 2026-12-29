# Recipe: Add gRPC Method

Use this when a feature adds or changes one method of a gRPC service.

## Files To Touch

- `api/<package>/v1/<name>.proto`
- `crates/core/src/` for the use case
- `crates/service/src/grpc/<resource>.rs` for the method
- `crates/service/src/grpc/error.rs` if a new outcome needs a code
- `crates/service/tests/it/calls.rs`

## Steps

1. Add the method and its own request and response messages to the contract. Use new field numbers. Document the errors in a comment. If the method changes nothing, set `idempotency_level = NO_SIDE_EFFECTS`. Otherwise it is audited.
2. Build. The compiler now reports the missing trait method.
3. Write the use case in `core` with `&Principal` as its first argument, and test it there.
4. Implement the method. Start with `permitted(request.extensions(), Role::...)`. Then parse, call, and map.
5. In a write, add `Changed(id)` to the extensions of the response. The audit record then names the resource.
6. Return field failures through `from_validation`, so clients get a `BadRequest` detail.
7. For a list, use `page_size` and `page_token`. Zero means the default size, and a negative size is an error.
8. If the package is new, register its service and set its health status.

## Invariants

- Existing field numbers and names do not change.
- `core` uses no generated type.
- The method fails closed when no caller is present.
- Server faults return a fixed message.

## Proof

- A test calls the method with the generated client.
- A test covers each status code and decodes the field violations.
- An invalid request without the role gives `PERMISSION_DENIED`, and not `INVALID_ARGUMENT`. Add the method to `a_missing_role_is_reported_before_an_invalid_request`.
- `make verify`
- A `grpcurl` call works against `make run`.

Example: [`grpc/widgets.rs`](../reference/examplegrpc/crates/service/src/grpc/widgets.rs) and [`calls.rs`](../reference/examplegrpc/crates/service/tests/it/calls.rs).
