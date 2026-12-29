# Linting

The single source for static analysis policy: what runs, why, and how to change it.

## Default Approach

Three tools run in the gate. All of them come with the pinned toolchain.

| Tool | Configuration | Command |
|---|---|---|
| `rustfmt` | none | `make fmt-check` |
| `clippy` and `rustc` lints | `[workspace.lints]` in `Cargo.toml`, thresholds in `clippy.toml` | `make lint` |
| `rustdoc` lints | none | `make doc` |

`cargo deny` checks dependencies. It belongs to [../operations/security.md](../operations/security.md#supply-chain).

### Warnings Fail The Gate, Not The Edit

Every lint is set to `warn`. The Makefile exports `CARGO_BUILD_WARNINGS=deny`, which turns each warning into a failure. Your editor and `cargo check` still show warnings while you work.

Prefer this to `RUSTFLAGS="-D warnings"`. That variable changes the flags of every dependency and forces a full rebuild. `build.warnings` applies only to local packages. It also covers Cargo's own lints. It needs Cargo 1.97 or newer.

Do not write `#![deny(warnings)]` in source. A new compiler release then breaks the build of anyone who compiles your crate.

### Compiler Lints

| Lint | Reason |
|---|---|
| `unsafe_code = "forbid"` | keeps application code free of `unsafe`; see [../foundations/unsafe-and-ffi.md](../foundations/unsafe-and-ffi.md) |
| `missing_docs` | every public item states its contract |
| `missing_debug_implementations` | every public type can appear in a log or a failed assertion |
| `unreachable_pub` | `pub` means public |
| `unused_lifetimes`, `redundant_lifetimes`, `trivial_numeric_casts` | removes noise that suggests meaning |

### Clippy Lints

The default groups stay on. The configuration adds the `pedantic` group and some lints from `restriction`.

- **`pedantic`** at `priority = -1`, so single lints can override it. It finds truncating conversions, arguments passed by value for no reason, missing `# Errors` sections, functions that are too long, and many API slips.
- **Explicit failure:** `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented`, `indexing_slicing`, `string_slice`, `let_underscore_must_use`, `map_err_ignore`.
- **Output:** `print_stdout`, `print_stderr`, `dbg_macro`.
- **Suppressions:** `allow_attributes`, `allow_attributes_without_reason`.

`clippy.toml` sets the thresholds. A function fails at 60 lines and at five levels of nesting. It also permits `unwrap`, `expect`, `panic!`, indexing, and `dbg!` in tests.

`crates/core/clippy.toml` repeats those settings and adds `disallowed-methods` for clocks and the environment. Clippy reads the nearest file and does not merge files, so the repetition is necessary.

### Cargo Lints

Cargo 1.100 added lints for manifests. They are on by default and fail the gate:

- `unused_dependencies` and `unused_workspace_dependencies` replace `cargo-machete` and `cargo-udeps`. They do not check `[dev-dependencies]`. Review those by hand.
- `missing_lints_inheritance` finds a member that forgot `[lints] workspace = true`.

### Considered And Excluded

| Lint or tool | Reason |
|---|---|
| `clippy::restriction` as a group | its lints contradict each other |
| `clippy::nursery` | incomplete by definition; too many false reports |
| `clippy::cargo` | reports duplicate versions that you cannot fix; `cargo deny` covers the rest |
| `as_conversions` | `pedantic` already reports lossy casts; this one also rejects harmless trait object casts |
| `clone_on_ref_ptr` | makes `Arc` coercion to `dyn Trait` awkward for little gain |
| `arithmetic_side_effects` | reports every `+`; use `checked_*` where input matters |
| a custom `rustfmt.toml` | the default style is the shared one |

`unused_async_trait_impl` is the only `pedantic` lint set to `allow`. In-memory implementations of async traits have nothing to await.

### Suppressions

Fix the code first. If the lint is wrong here, suppress it on the smallest item:

```rust
#[expect(clippy::unnecessary_wraps, reason = "clap value parsers return a Result")]
```

- Use `#[expect]`, never `#[allow]`. The compiler warns when the lint stops firing.
- State a reason that a reviewer can check.
- Never suppress a lint for a whole crate, with one exception. A crate under `tests/` may start with `#![expect(clippy::unwrap_used, reason = "...")]`. With Clippy 1.101, the test allowance does not reach helper functions in the `tests/` folder of a workspace member.
- Put generated code in its own crate with its own `[lints]` table.

### Changing The Set

Change these together, in one pull request:

1. [../templates/Cargo.toml.txt](../templates/Cargo.toml.txt)
2. the four manifests under [../reference/](../reference/)
3. the tables in this document

`./verify` at the root of this handbook fails when the lint tables differ. `make verify` must pass in all four references.

### Raising The Toolchain

A new Rust release brings new lints. Treat the update as its own change. Fix or exclude each new finding, and record exclusions in the table above.

## Common Mistakes And Forbidden Patterns

- `#[allow(...)]` with no reason.
- A lint turned off for the workspace to silence one line.
- `cargo clippy` without `--all-targets`. It then skips the tests.
- `cargo clippy --fix` committed without reading the diff.
- A member crate without `[lints] workspace = true`.
- `channel = "stable"`, so new lints arrive in unrelated pull requests.

## Verification And Proof

```bash
make lint
make doc
```

To confirm that the gate rejects a violation, add `let _: u8 = "1".parse().unwrap();` to a non-test function and run `make lint`. It must fail.

## Where To Go Next

- The lint index: [Clippy Lints](https://rust-lang.github.io/rust-clippy/stable/)
- Cargo's own lints: [The Cargo Book, Lints](https://doc.rust-lang.org/cargo/reference/lints.html)
- Style that lints cannot check: [../foundations/style-and-review.md](../foundations/style-and-review.md)
