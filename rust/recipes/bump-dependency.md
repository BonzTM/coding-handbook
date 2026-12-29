# Recipe: Bump Dependency

Use this when you add, update, or remove a crate, or raise the Rust toolchain.

## Files To Touch

- the root `Cargo.toml` and `Cargo.lock`
- callers of a changed API
- `deny.toml`, if an exception changes
- `rust-toolchain.toml`, `rust-version`, and the `Dockerfile` for a toolchain change
- `CHANGELOG.md`, if operators or users notice

## Steps For An Update

1. Read the changelog between the two versions. For a major version, read the migration guide.
2. Update one crate:

   ```bash
   cargo update <crate>
   ```

   For a new major version, change `[workspace.dependencies]` first.
3. Read the diff of `Cargo.lock`. Ask why each new crate appeared.
4. Look for duplicates with `cargo tree --duplicates`. Two versions of `opentelemetry`, `rustls`, or `http` usually mean that related crates must move together.
5. Run `make verify`, and `make test-integration` for a storage or broker crate.

## Steps For A New Crate

1. Answer the questions in [../decisions/framework-selection.md](../decisions/framework-selection.md#approval-questions) in the pull request.
2. Look at what it brings: `cargo info <crate>`, then `cargo tree -p <crate>`.
3. Turn off default features you do not need.
4. If it is an adapter, add a `wrappers` rule to `deny.toml`.

## Steps For A Security Fix

1. Read the advisory and check whether your code reaches the affected function.
2. If the fixed version is younger than the cooldown, allow it for one command:

   ```bash
   CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo update <crate> --precise <version>
   ```

   The lock file then names it, so later builds accept it.
3. If no fix exists, remove the crate, replace it, or add an `ignore` entry with a reason and an owner.
4. Release the fix. Do not wait for the next regular release.

## Steps For A Toolchain

1. Read the release notes, above all "Compatibility Notes".
2. Change `rust-toolchain.toml`, `rust-version` in an application, and the `Dockerfile` together.
3. Fix or exclude each new lint. See [../quality/linting.md](../quality/linting.md#raising-the-toolchain).
4. Keep this change alone in its pull request.

## Invariants

- `Cargo.lock` changes only through Cargo.
- One pull request has one reason.
- No `[patch]` section reaches `main`.
- An exception in `deny.toml` has a reason, an owner, and an end.

## Proof

- `make verify`, which runs `cargo deny`
- The pull request says what changed in behavior, or that nothing did.
