# 0004. Pass use cases to router builders

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

FastAPI documents `Depends` for injection, and this handbook used it to give a route its use case. A provider function then reads an object from `app.state`, which has the type `Any`. Tests replaced it through `dependency_overrides`.

## Decision

`build_<resource>_router(use_case)` receives the use case. `main.py` calls it. `Depends` and `Annotated` types stay for values of one request, such as the caller or the idempotency key.

## Consequences

### Good

- `main.py` shows the whole graph, and mypy checks it.
- A test passes a fake to `build_http_app()`. No override can leak into another test.

### Bad

- It differs from the FastAPI tutorial. A route is a function inside a function.

## Alternatives Considered

- **`Depends` with a provider.** Rejected: the provider reads an untyped global object, and a missing one fails only when a request arrives.
