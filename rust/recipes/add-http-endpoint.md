# Recipe: Add HTTP Endpoint

Use this when a feature adds or changes one HTTP route.

## Files To Touch

- `crates/core/src/service.rs` and the domain types it needs
- `crates/service/src/http/<resource>.rs` for wire types and the handler
- `crates/service/src/http/mod.rs` for the route
- `crates/service/src/http/error.rs` if a new outcome needs a status
- `crates/service/tests/it/<resource>.rs`

## Steps

1. Write the use case in `core`. Take `&Principal` first and call `require(Role::...)` before anything else.
2. Add its tests in `crates/core/tests/`, including the wrong role and another tenant.
3. Define request and response types in the HTTP module, with `rename_all = "camelCase"` and `ToSchema`. Derive `Deserialize` or `Serialize` there only.
4. Write the handler. Take the caller from `Reader` or `Writer`, before every argument that reads the request. Then parse into `core` types, call the use case, convert the result. Report all invalid fields together.
5. Describe it with `#[utoipa::path]`, and add it to `openapi.rs`. Run `make openapi` and review the change.
6. Register the route next to the others. It then inherits every layer.
7. If the use case has a new failure, add it to the match in `error.rs` with a stable `code`.
8. For a list, add a cursor and a page size. For a create, follow [add-idempotent-write.md](add-idempotent-write.md).

## Invariants

- The handler contains no SQL and no business rule.
- Every failure is a problem document.
- The role is checked before the request is read, and again in `core`.
- The route template is the metric attribute.

## Proof

- One test compares the success response with its exact text.
- One test covers each failure and its `code`.
- `a_caller_without_a_role_is_denied_before_its_request_is_read` finds the route in the OpenAPI document and covers it.
- `make verify`
- `make run`, then call the route with `curl` and read the access log line.

Example: [`http/widgets.rs`](../reference/exampleservice/crates/service/src/http/widgets.rs) and its [tests](../reference/exampleservice/crates/service/tests/it/widgets.rs).
