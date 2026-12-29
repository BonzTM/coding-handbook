# Recipe: Release Library Version

Use this when you publish a crate to crates.io or an internal registry.

WARNING: A published version is permanent. You can yank it, but you cannot delete or replace it.

## Files To Touch

- `Cargo.toml` for `version`, and for `rust-version` if it rises
- `CHANGELOG.md`
- `README.md`, if examples change

## Before The First Release

1. Fill in `description`, `license`, `repository`, `keywords`, and `categories`. Remove `publish = false`.
2. Check the name on crates.io.
3. Look at the public API with `cargo doc --open`. Make everything else private.
4. Mark enums and structs that may grow as `#[non_exhaustive]`.
5. Give the main items an example.
6. Publish the first version by hand. crates.io needs an existing crate before you can set up [trusted publishing](https://crates.io/docs/trusted-publishing).
7. Link the repository and the `publish.yml` workflow in the crate's settings.
8. Copy [../templates/github-workflows-publish-crate.yml](../templates/github-workflows-publish-crate.yml) and require an approval on its environment.

## Steps

1. Compare the API with the last release:

   ```bash
   cargo semver-checks
   ```

2. Choose the version. Use a major for a breaking change, a minor for an addition or a higher `rust-version`, and a patch for a fix.
3. Check for behavior changes that the tool cannot see.
4. Move the `Unreleased` entries in the changelog under the new version and date.
5. Look at what will be published:

   ```bash
   cargo package --list
   cargo publish --dry-run --locked
   ```

6. Merge the pull request. Tag the merge commit `v1.2.3` and push the tag.
7. Approve the workflow run.

## If A Release Is Bad

1. Publish a fixed version.
2. Yank the bad one: `cargo yank --version 1.2.3`. Existing lock files keep working.
3. For a vulnerability, file an advisory with RustSec.

## Invariants

- The tag, the manifest, and the changelog name the same version.
- CI publishes. No laptop holds a token.
- The oldest supported toolchain compiles the crate.

## Proof

- `make verify` and `make msrv`
- docs.rs shows the new version.
- A new project can add the crate and run the README example.
