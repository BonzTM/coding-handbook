# CI and Release

How a .NET project is checked and published. CI runs the same command as a developer.

## Default Approach

`pwsh ./verify.ps1` is the only gate. Each stage stops at the first failure:

| Stage | Command | Finds |
|---|---|---|
| restore | `dotnet restore --locked-mode` | a changed or missing `packages.lock.json` |
| format-check | `dotnet format --verify-no-changes` | a difference from `.editorconfig` |
| build | `dotnet build -c Release -warnaserror`, and once more without Infrastructure | warnings, analyzer findings and a crossed boundary |
| test | `dotnet test` for each unit project | broken behavior, a changed contract, a model without a migration |
| audit | `dotnet list package --vulnerable --include-transitive` | a known vulnerability of any severity |

`-Integration` adds the projects that end in `IntegrationTests`. They start their dependencies with Testcontainers and need Docker.

The [CI workflow](../templates/github-workflows-ci.yml) has four jobs:

- `verify` runs the gate on Linux, Windows and macOS.
- `integration` runs it with `-Integration` on Linux, because only those runners have Docker.
- `contract` compares the OpenAPI document with the base branch and fails on a breaking change.
- `image` builds the image.

## Release Defaults

- The tag is the version: `v1.2.3`, or `<service>/v1.2.3` in a [suite](../../platform/suite.md#ci-and-release). No file repeats it.
- The workflow removes the prefix and passes `1.2.3` to the build. An assembly or a package cannot have a `v`.
- Tag a commit of `main`. The workflow refuses another one, and it runs the gate again.

### Release Pipeline

The [release workflow](../templates/github-workflows-release.yml) produces the [release evidence](../../platform/operations.md#release-evidence):

1. Run the gate with the integration tests.
2. Build the image once.
3. Scan it. Stop at a high or critical finding that has a fix.
4. Push the image that was scanned.
5. Attest the provenance and the SBOM for its digest.

Deploy the digest that the job summary shows. Verify it before the rollout:

```bash
gh attestation verify oci://ghcr.io/<org>/<repo>@<digest> --repo <org>/<repo>
```

### NuGet Package Publishing

- The `package` job packs with `-p:Version`, attests the files and pushes them.
- It uses [trusted publishing](https://learn.microsoft.com/nuget/nuget-org/trusted-publishing). nuget.org gives the workflow a key for one hour, and the repository stores none.
- `EnablePackageValidation` compares the public API with `PackageValidationBaselineVersion`. Set it after the first release.
- Follow [release-library-version.md](../recipes/release-library-version.md).

### Dependency Updates

- [dependabot.yml](../templates/dependabot.yml) covers packages, the SDK, the images, the compose file and the actions. Renovate is an alternative.
- Its cooldown delays a new version by a week. A security update has no delay.
- Read the changes of `packages.lock.json`. They show the indirect updates.
- Move `global.json` and the SDK image together. The image build fails when they differ.
- Follow [bump-dependency.md](../recipes/bump-dependency.md).

### Changelog Policy

- Keep `CHANGELOG.md` in the [Keep a Changelog](https://keepachangelog.com/en/1.1.0/) format.
- Add an entry in the pull request that an operator or a client will notice: a key, a migration, a port, a default or a contract.
- At a release, rename `Unreleased` to the version and the date.

## Compatibility And Rollback

- Deploy in the [platform order](../../platform/suite.md#deploy-order). Each step can stop and go back.
- Roll back to the previous digest. The schema stays, because the previous version runs against it.
- For a contract change, follow [contracts-and-compatibility.md](../foundations/contracts-and-compatibility.md).

## Common Mistakes And Forbidden Patterns

- A command in the workflow that `verify.ps1` does not have.
- An image that is built again after the scan.
- A deployment by tag.
- An API key for nuget.org in the repository secrets.
- A version in a project file.
- A dependency update that someone merges without reading the lock file.

## Verification And Proof

- The CI run of the release commit is green on all three systems.
- `gh attestation verify` accepts the digest.
- The log records of the running container name the version of the tag.
- A rollback to the previous digest works against the new schema.
