# Crate And Module Design

Boundaries, visibility, and dependency direction for Rust code that stays maintainable as it grows.

## Default Approach

A crate is a boundary the compiler enforces. A module is a boundary reviewers enforce. Use a crate where a violation would be expensive, and a module everywhere else.

### Dependency Direction

| Crate | Can depend on | Must not depend on |
|---|---|---|
| `core` | small pure crates: `thiserror`, `jiff`, `uuid`, hashing | web frameworks, drivers, async runtimes, `serde` for wire types |
| `service` | `core` and every adapter crate | nothing depends on it |
| `api` (generated) | the code generator's runtime | `core`, `service` |

Two checks in the gate enforce this:

1. `core` does not list the adapter crates, so `use axum::Router;` inside it fails to compile.
2. `deny.toml` names the only crates allowed to depend on each adapter. Adding `axum` to `core/Cargo.toml` fails `make deny`.

A third check bans ambient state. [../templates/core-clippy.toml](../templates/core-clippy.toml) disallows clock and environment reads in `core`. Pass time and settings as arguments.

### When To Split A Crate

Split when at least one of these is true:

- a boundary must be enforced by the compiler
- generated code needs different lints
- two binaries share the code
- the code has its own release schedule
- a measured build is slow because one crate changes often and everything waits for it

Do not split to make the tree look tidy. Follow [../recipes/add-workspace-crate.md](../recipes/add-workspace-crate.md).

### Traits At The Consumer

Define a trait in the crate that calls it, and name it after what the caller needs. `WidgetStore` lives in `core` next to the service that uses it. The PostgreSQL implementation lives in `service/src/db`.

Choose the weakest tool that works:

| Need | Use |
|---|---|
| one implementation | the concrete type, no trait |
| a real implementation and an in-memory one, chosen at startup | a generic parameter: `WidgetService<S: WidgetStore>` |
| a value chosen at run time, with synchronous methods | `Arc<dyn Trait>`, as the references do for `Clock` |
| a closed set of variants | an enum, as `Authenticator` in [`auth/`](../reference/exampleservice/crates/service/src/auth/mod.rs) |

This order matches the advice in Microsoft's [Pragmatic Rust Guidelines](https://microsoft.github.io/rust-guidelines/guidelines/) to prefer types over generics and generics over `dyn` traits.

Write async trait methods as functions that return `impl Future + Send`:

```rust
pub trait WidgetStore: Send + Sync + 'static {
    fn get(
        &self,
        tenant: &TenantId,
        id: &WidgetId,
    ) -> impl Future<Output = Result<Option<Widget>, StoreError>> + Send;
}
```

Implementations can still use `async fn`. The explicit `Send` lets callers spawn the future on a multi-threaded runtime. A plain `async fn` in a public trait does not promise that. Traits written this way do not support `dyn`. If you need `dyn` with async methods, use the `async-trait` crate and accept one allocation per call.

### Visibility

- Start private. Use `pub(crate)` to share inside a crate and `pub` only for the crate's interface.
- Declare modules as private `mod` and re-export the public items from `lib.rs`. Each item then has one public path.
- The `unreachable_pub` lint reports a `pub` item that no other crate can reach.
- Do not use glob re-exports. They publish whatever a module gains later.

### Module Layout

- Split files by responsibility: `widgets.rs`, `keys.rs`, `error.rs`. Do not create `types.rs`, `traits.rs`, or `utils.rs`.
- Use `name.rs` for a leaf module. Use `name/mod.rs` when it has children. Pick one style for parents and keep it.
- Keep unit tests in a `#[cfg(test)] mod tests` block at the end of the file they test.

### Constructors And Builders

- Name the main constructor `new`. Name conversions `from_*`, `parse`, or `connect` when they can fail or do I/O.
- Take required dependencies as arguments. A long argument list that shows real dependencies is better than a container that hides them.
- Use a plain struct with public fields when every setting is required and any combination is valid, as `Consumer` in [`consumer.rs`](../reference/exampleworker/crates/service/src/messaging/consumer.rs).
- Use a builder only when several settings are optional. Validate in `build()` and return a `Result`.

### Cargo Features

- Use features in libraries to make a dependency optional. Applications rarely need them.
- Features must be additive. Cargo builds the union of all requested features, so one that removes behavior breaks an unrelated crate.
- Never create features that cannot be enabled together. Use a run-time setting.
- The gate runs with `--all-features`. A library with several features must also test them alone, with `cargo hack --each-feature`.

### Generics

- Write the concrete function first. Add a type parameter for the second real caller.
- Accept `&str`, `&[T]`, and `&Path` before `impl AsRef<_>`. Reserve the generic form for public library functions.
- Put bounds on the `impl` or function that needs them, not on the struct.
- Avoid macros. A macro hides control flow and types from readers and tools. Use one only when a function or trait cannot express the pattern.

## Common Mistakes And Forbidden Patterns

- A `common`, `shared`, or `utils` crate that every other crate depends on.
- A trait for every struct, added "for testing", with one implementation.
- `core` types that derive `Serialize` so a handler can return them.
- `sqlx::Error` or `axum::StatusCode` in a `core` signature.
- A generic parameter that spreads through ten types because one leaf needed it.
- A `prelude` module in an application.
- `static` mutable state or a `LazyLock` that reads configuration.

## Verification And Proof

- `make lint` and `make deny` pass. Together they check the dependency rules.
- `cargo tree -p <app>-core --depth 1` lists only pure crates.
- `cargo doc --open` shows a public interface that looks intentional.
- For each trait, you can name two implementations. If you cannot, delete the trait.

## Where To Go Next

- Types that carry the domain rules: [data-modeling.md](data-modeling.md)
- Ownership in function signatures: [ownership-and-api-design.md](ownership-and-api-design.md)
- Shared building blocks: [shared-constructs.md](shared-constructs.md)
