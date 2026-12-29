# Recipe: Release A Library Version

Use this to publish a module that others import. For an image, see [ci-and-release.md](../operations/ci-and-release.md#release-an-image).

## Files To Touch

- `CHANGELOG.md`
- `go.mod` and the imports, for a new major version from 2

## Steps

1. Compare the exported API with the last release:

   ```bash
   go run golang.org/x/exp/cmd/gorelease@latest -base=v1.3.0
   ```

2. Choose the version from the result: breaking is major, an addition is minor, a fix is patch.
3. From version 2, end the module path in `/v2` and change all imports.
4. Move the `Unreleased` section of the changelog under the version and the date. Merge it.
5. Tag the commit on `main`:

   ```bash
   git switch main && git pull --ff-only
   git tag -a v1.4.0 -m "v1.4.0"
   git push origin v1.4.0
   ```

6. Confirm that the proxy has it: `GOPROXY=https://proxy.golang.org go list -m <module>@v1.4.0`.

## Invariants

- **Never move or delete a published tag.** The checksum database has it, and every user gets an error. Publish a new version, and mark the bad one with `retract` in `go.mod`.
- The tag has a `v` and three numbers. It is annotated, so it records who released the version and when.
- `go.mod` has no `replace`.

## Proof

- `make verify` passed on the tagged commit.
- A new module can `go get` the version and compile an example.
