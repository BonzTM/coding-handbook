# Style And Review

Naming, documentation, and review questions.

## Default Approach

`rustfmt` with default settings decides layout. Clippy decides most idioms. Reviewers spend their time on design, correctness, and names.

### Naming

Follow the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/naming.html).

- Treat an acronym as one word: `HttpConfig`, not `HTTPConfig`.
- Getters have no `get_` prefix: `name()`, not `get_name()`.
- Conversion prefixes state the cost: `as_` is free, `to_` does work, `into_` consumes the value.
- Do not repeat the module in the name: `config::HttpConfig` is fine, `http::HttpServerModule` is not.
- Name a boolean so that `if` reads well: `is_empty`, `has_more`.
- Avoid words that say nothing: `Manager`, `Helper`, `Data`, `Info`, `process`, `handle_stuff`.

### Function Design

- Give a function one job that a short verb phrase names.
- Aim for 30 lines. Clippy fails the gate at 60. Split by responsibility, not by length.
- Return early. `let ... else` and `?` keep the main path at the left margin.
- Separate decisions from I/O. A function that computes a retry delay takes the random draw as an argument.
- Prefer a `match` that lists every case to a chain of `if let`.
- Use iterator chains while they read as one sentence. Switch to a `for` loop when a closure needs a second statement or an early exit.

### Documentation

- Every crate and module starts with `//!` text that says what it owns.
- Every public item has a `///` comment. The `missing_docs` lint enforces it in every crate.
- The first line is one short sentence. State the contract, not the implementation.
- Add `# Errors`, `# Panics`, and `# Safety` sections where they apply. Clippy checks for them.
- Give each important public function in a library an example. `cargo test` runs it, so it cannot go stale.
- Use intra-doc links: ``[`WidgetStore`]``. The gate fails on broken ones.

### Comments

Explain why, not what. Good subjects are a constraint from outside, a rejected alternative, or a consequence that is easy to miss.

```rust
// The runtime waits for `spawn_blocking` when it stops.
thread::spawn(work);
```

Delete a comment that repeats the code. Do not leave commented-out code.

### Idioms

- Import types by name. Import a module and qualify its functions when the bare name is unclear: `fs::read`, `io::stdin`.
- Use `LazyLock` for a value computed once from constants. Do not add `once_cell` or `lazy_static`.
- Use `std` first. Recent releases absorbed many small crates.

How to suppress a lint is in [linting.md](../quality/linting.md#suppressions).

## Review Questions

- Can a value of this type be invalid?
- What happens if this future is dropped at each `.await`?
- What happens on the second call, the thousandth, and the concurrent one?
- Who sees this error, and can they act on it?
- Is this trait, generic, macro, or crate needed today?
- Is there a test that fails without this change?
- Does a new dependency have a written reason?

## Common Mistakes And Forbidden Patterns

- A custom `rustfmt.toml` for taste. It makes the code look foreign to every Rust reader.
- Glob imports outside tests.
- `return` on the last expression.
- A function with `and` in its name.
- A doc comment that restates the signature.
- Clever trait bounds where two short functions would do.
- `mod.rs` files that contain logic as well as declarations and wiring.

## Verification And Proof

`make fmt-check`, `make lint`, and `make doc` pass. The reviewer used [pr-review.md](../checklists/pr-review.md).
