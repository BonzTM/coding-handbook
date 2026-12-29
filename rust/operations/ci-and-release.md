# CI And Release

One gate for people and machines, and a release without manual steps. The [platform](../../platform/operations.md#release-evidence) owns the evidence of a release.

## Default Approach

`make verify` is the gate. CI runs it on every pull request and on `main`.

| Stage | Command | Catches |
|---|---|---|
| `lock-check` | `cargo metadata --locked` | a `Cargo.lock` that does not match the manifests |
| `fmt-check` | `cargo fmt --all --check` | layout |
| `lint` | `cargo clippy --workspace --all-targets --all-features` | defects, style, unused dependencies |
| `test` | `cargo test --workspace --all-features` | behavior and stale documentation examples |
| `doc` | `cargo doc --no-deps` | broken links in documentation |
| `deny` | `cargo deny check` | advisories, licenses, banned crates, unknown sources |
| `build` | `cargo build --workspace` | binaries that do not link |

Every command uses `--locked`. Warnings are errors.

A separate job runs `make test-integration` with a PostgreSQL container. A worker also needs NATS. A third job runs `make openapi-breaking` for a pull request that changes an HTTP API. It needs the full history (`fetch-depth: 0`), because it reads the document of the target branch. Make all jobs required. The gate alone does not test SQL. [github-workflows-ci.yml](../templates/github-workflows-ci.yml) has all of them.

### Pipeline Rules

- CI calls the Makefile. It does not repeat the commands.
- `rust-toolchain.toml` selects the compiler. CI does not name a version.
- Cache with `Swatinem/rust-cache`. It keeps dependencies and skips your own crates.
- Tools have pinned versions in the Makefile and install into `.tools/`.
- A flaky test is a defect. Do not add a retry.

### Slower Checks

Run these on a schedule or on demand, not on each pull request:

- `cargo update` followed by `make verify`, to learn early what the next update breaks
- Miri for crates with `unsafe`
- fuzz targets
- `cargo hack --each-feature` for libraries with features
- `make deny` on `main` every day. An advisory can appear without any change to your code.

### Dependency Updates

[../templates/dependabot.yml](../templates/dependabot.yml) opens weekly pull requests for crates, the toolchain, base images, and actions. Its cooldown matches the one in Cargo. Review each one with [../recipes/bump-dependency.md](../recipes/bump-dependency.md).

Raise the toolchain within a few weeks of each release. Rust supports only the latest stable version, and small steps are easy.

### Releasing A Service

1. Set the version in `[workspace.package]` and update the changelog in one pull request.
2. Merge it. Tag the merge commit `v1.2.3`.
3. [The release workflow](../templates/github-workflows-release.yml) checks that the commit is on `main` and that the tag matches the manifest. It runs the gate, builds once, scans, pushes, and attests the SBOM and the provenance.
4. Deploy the digest that the workflow prints. Do not build another image.

In a suite, the tag is `<service>/v1.2.3`. The comment at the top of the workflow names the two lines to change.

For a command line tool, set `CARGO_PROFILE_RELEASE_TRIM_PATHS=object` in the release job when its manifest must stay readable by older versions of Cargo.

### Releasing A Library

Follow [../recipes/release-library-version.md](../recipes/release-library-version.md). [The publish workflow](../templates/github-workflows-publish-crate.yml) uses trusted publishing. crates.io gives the job a short-lived token, so the repository stores none.

A version on crates.io is permanent. You can yank it, which stops new projects from selecting it. You cannot replace it.

### Changelog

Keep `CHANGELOG.md` in the [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) format. Add the entry in the pull request that makes the change. An entry is required for a change to configuration, migrations, ports, default limits, public APIs, or the minimum Rust version.

### Rollback

- Keep the previous image. Rolling back means deploying it.
- A schema change must work with the previous version.
- Never move a tag. Release a new version.

## Common Mistakes And Forbidden Patterns

- A gate that passes locally and differs in CI.
- `continue-on-error` on a failing check.
- `cargo install` of the latest version of a tool in CI.
- A crates.io token stored as a secret when trusted publishing is available.
- A release built on a laptop.
- `cargo publish --allow-dirty`.

## Verification And Proof

- A pull request with a formatting error, a lint, or a failing test cannot merge. Try it once.
- The released binary prints the tagged version and commit.
- The changelog has a heading for the tag.
- A rollback has been practiced.

Before a release, complete [release.md](../checklists/release.md).
