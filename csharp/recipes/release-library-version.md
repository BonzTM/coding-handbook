# Recipe: Release A Library Version

Use this to publish a version of a NuGet package. For a service, use the [release checklist](../checklists/release.md). The policy is in [ci-and-release.md](../operations/ci-and-release.md#nuget-package-publishing).

## Files To Touch

- `CHANGELOG.md`
- `src/<App>/<App>.csproj` — only `PackageValidationBaselineVersion`, or the package metadata

## Steps

1. Do this once: add a trusted publishing policy on nuget.org for the repository and `release.yml`. Create the GitHub environment `nuget` with a reviewer. Add the secret `NUGET_USER` with the profile name.
2. Choose the version from the change of the public API:
   - a removed or changed member, or a changed behavior: major
   - a new member: minor
   - anything else: patch
3. Read the diff for each new `public` type and member. Each one is a promise, and nothing reports an accidental one. Then look for breaks: `dotnet pack -c Release -p:PackageValidationBaselineVersion=<last version>` fails on a breaking change. For a major version, record each break with `-p:GenerateCompatibilitySuppressionFile=true`.
4. Rename `Unreleased` in `CHANGELOG.md` to the version and the date.
5. Run `pwsh ./verify.ps1` and merge the pull request.
6. Tag the merge commit and push the tag:

   ```bash
   git tag -a v1.2.3 -m "v1.2.3"
   git push origin v1.2.3
   ```

7. Approve the `nuget` environment in the workflow run.
8. Set `PackageValidationBaselineVersion` to the new version in the next pull request.

## Invariants To Preserve

- Only the workflow publishes. It takes the version from the tag.
- A published version never changes. Repair a bad release with a new patch version.
- A breaking change has a major version and a [deprecation](deprecate-and-remove-contract.md) before it.

## Proof

- The workflow run is green, and the package page shows the version.
- `dotnet add package <App> --version 1.2.3` and `dotnet build` succeed in a scratch project.
- `gh attestation verify <file>.nupkg --repo <org>/<repo>` accepts the file of the workflow artifact `packages`. nuget.org adds its signature, so the downloaded package has another digest.
