# Recipe: Add Workspace Crate

Use this when code needs a boundary that the compiler enforces.

## Files To Touch

- `crates/<name>/Cargo.toml` and `crates/<name>/src/lib.rs`
- the root `Cargo.toml`
- `deny.toml`, if the crate changes who may use a dependency
- `CODEOWNERS`

## Steps

1. Confirm a reason from [../foundations/crate-and-module-design.md](../foundations/crate-and-module-design.md#when-to-split-a-crate). Without one, add a module.
2. Create the crate as a sibling under `crates/`. Name it `<app>-<role>`.
3. Inherit the shared settings:

   ```toml
   [package]
   name = "app-billing"
   version.workspace = true
   edition.workspace = true
   rust-version.workspace = true
   license.workspace = true
   publish.workspace = true

   [lints]
   workspace = true
   ```

4. Add it to `[workspace.dependencies]` with its path.
5. Move the code. Make public only what the other crates call.
6. If the crate must stay free of an adapter, name the allowed users in `deny.toml` with `wrappers`.
7. If it is pure, copy `crates/core/clippy.toml` into it.

## Invariants

- Dependencies point in one direction. Cargo rejects cycles.
- No crate exists only to hold leftovers.
- Each crate states its purpose in the first line of `lib.rs`.

## Proof

- `cargo tree -p <name> --depth 1` lists what you expect.
- Adding a forbidden import fails to compile. Try it once.
- `make verify`
