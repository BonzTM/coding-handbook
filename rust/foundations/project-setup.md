# Project Setup

Default repository shape, toolchain policy, and bootstrap steps for new Rust projects.

## Default Approach

Pick the smallest shape that enforces the boundaries you need.

| Shape | Use it for | Exemplar |
|---|---|---|
| One package with `src/lib.rs` and a thin `src/main.rs` | command line tools and libraries | [../reference/examplecli/](../reference/examplecli/) |
| Workspace with `crates/core` and `crates/service` | HTTP services, gRPC services, and workers | [../reference/exampleservice/](../reference/exampleservice/), [../reference/examplegrpc/](../reference/examplegrpc/), [../reference/exampleworker/](../reference/exampleworker/) |

The workspace costs one extra `Cargo.toml`. In return, the compiler rejects a web framework or driver inside the domain. Do not start with more crates than that. [crate-and-module-design.md](crate-and-module-design.md) says when to split further.

Always put behavior in a library target. Integration tests, documentation tests, and other crates can only use `lib.rs`. Code that lives in `main.rs` is out of their reach.

### Bootstrap

1. Copy the exemplar that matches your shape.
2. Rename the packages and replace the example domain.
3. Copy the governance files you need from [../templates/](../templates/README.md).
4. Run `cargo metadata --format-version 1 >/dev/null` to refresh `Cargo.lock`.
5. Run `make fmt`. New names change the order of imports.
6. Run `make verify`.

### Preferred Tree

```text
repo/
  .cargo/config.toml       # publish-age cooldown, offline query checks
  .sqlx/                   # committed query metadata, if the repo uses SQLx
  Cargo.toml               # members, versions, lints, release profile
  Cargo.lock               # committed
  Makefile                 # the only verification entrypoint
  clippy.toml              # lint thresholds
  deny.toml                # advisories, licenses, banned crates
  rust-toolchain.toml      # exact toolchain
  api/                     # .proto files, the OpenAPI document, event schemas
  crates/
    core/                  # domain rules and the traits they need
      clippy.toml          # bans clocks and environment reads
    service/               # adapters, configuration, and the binary
      migrations/
      src/
        main.rs            # parse, run, report the exit status
        lib.rs             # assembly and lifecycle
        config/
        telemetry/
        db/
        http/
      tests/it/main.rs     # one integration test binary
```

Keep every crate as a sibling under `crates/`. Never nest one crate inside another.

### What Goes Where

- `crates/core`: domain types, use cases, and the storage traits they consume. Its dependency list is the architecture rule.
- `crates/service/src/lib.rs`: builds dependencies, starts work, and drains it. Readable from top to bottom.
- `crates/service/src/config/`: the only module that reads flags or environment variables.
- `crates/service/src/http`, `grpc`, `db`, or `messaging`: one adapter each.
- `crates/api`: generated code, when there is any. It keeps generated code out of the workspace lints.

## Toolchain Policy

- Pin an exact version in `rust-toolchain.toml`. `rustup` installs it on first use, so local and CI builds match. Dependabot raises the pin; see [../templates/dependabot.yml](../templates/dependabot.yml).
- Use the 2024 edition for all new code. Editions are per crate, so an older dependency is not a reason to stay behind.
- Use stable features only. A nightly toolchain needs a decision record. Tools such as Miri and `cargo-fuzz` may use nightly outside the gate.

`rust-version` means different things for the two kinds of crate:

| Kind | Rule |
|---|---|
| Application | Set it to the pinned toolchain's minor version. You control every build, so support nothing older. |
| Library | Set it to the oldest version you test. Prove it with `make msrv` in CI. Raise it in a minor release. |

### Cargo.lock

Commit it for applications and libraries. The Cargo book says: ["When in doubt, check Cargo.lock into the version control system"](https://doc.rust-lang.org/cargo/guide/cargo-toml-vs-cargo-lock.html). Downstream users of a library ignore its lock file, so committing it does not constrain them. Pass `--locked` in every automated command so a stale file fails instead of changing.

### Dependencies In A Workspace

- List every version once, in `[workspace.dependencies]`. Members write `name.workspace = true`.
- Turn off default features when you use a small part of a crate, and list the features you need.
- Write `[lints] workspace = true` in every member. Workspace lints are not inherited by default. Cargo's `missing_lints_inheritance` lint reports a member that forgot.
- Remove unused dependencies. Cargo's `unused_dependencies` lint reports them and the gate fails on it. It does not check `[dev-dependencies]`.

### Publish-Age Cooldown

[../templates/cargo-config.toml](../templates/cargo-config.toml) sets `global-min-publish-age = "7 days"`. Cargo then ignores versions published in the last week, unless `Cargo.lock` already names them. The delay gives maintainers and scanners time to find a malicious release before you build it. [RFC 3923](https://rust-lang.github.io/rfcs/3923-cargo-min-publish-age.html) has the full reasoning. To take an urgent security fix early, follow [../recipes/bump-dependency.md](../recipes/bump-dependency.md).

## Build Profiles

The release profile in [../templates/Cargo.toml.txt](../templates/Cargo.toml.txt) sets three keys:

| Key | Reason |
|---|---|
| `lto = "thin"` | smaller, faster binaries for a moderate increase in link time |
| `strip = "debuginfo"` | removes debug information and keeps symbols, so backtraces name functions |
| `trim-paths = "object"` | removes local paths from the binary |

Keep `panic = "unwind"`, the default. Servers depend on it to turn a panicking request into a 500 response. See [errors-and-logging.md](errors-and-logging.md#panics). Leave `opt-level` and `codegen-units` alone until a benchmark shows a gain.

If debug builds are slow, set `debug = "line-tables-only"` in `[profile.dev]` first. Backtraces keep their line numbers. The Cargo book's [build performance chapter](https://doc.rust-lang.org/cargo/guide/build-performance.html) lists further options with their costs.

## License And Headers

- Commit a `LICENSE` file on day one and set `license` in `[workspace.package]`. `cargo deny` reads it.
- Set `publish = false` in every crate you do not mean to release. It blocks an accidental `cargo publish`.
- Do not add per-file copyright headers unless policy requires them. If it does, add SPDX headers everywhere and check them in the gate.

## Common Mistakes And Forbidden Patterns

- A binary-only package whose logic no integration test can reach.
- A workspace of ten small crates on day one.
- Version numbers repeated in member manifests.
- A member without `[lints] workspace = true`.
- `channel = "stable"` in `rust-toolchain.toml`. The build then changes on the day a new release appears, and new lints fail unrelated changes.
- A `Cargo.lock` listed in `.gitignore`.
- A `[patch]` section or a git dependency used in place of a released version. `deny.toml` rejects unknown git sources.
- Global `cargo install` steps in a setup guide. The Makefile installs pinned tools into the repository.

## Verification And Proof

```bash
make verify
cargo tree --depth 1
```

Setup is done when `make verify` passes from a clean clone, the crate tree matches the intended boundaries, and `LICENSE` is present.

## Where To Go Next

- Boundaries between crates and modules: [crate-and-module-design.md](crate-and-module-design.md)
- What the lint configuration enforces: [../quality/linting.md](../quality/linting.md)
- Choosing dependencies: [../decisions/framework-selection.md](../decisions/framework-selection.md)
