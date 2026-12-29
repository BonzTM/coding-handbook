# Recipe: Release A Library Version

Use this when you publish a package. The [release checklist](../checklists/release.md) is the gate.

## Before The First Release

1. Delete `"private": true` from `package.json`. A project of the `package` shape has no such line. npm refuses a private package at the last step, and `npm stage publish --dry-run` does not check it. `release-version.mjs --publish` does.
2. Add the release workflow as a [trusted publisher](https://docs.npmjs.com/trusted-publishers) in the npm settings of the package.
3. Create the GitHub environment `npm`. Add a reviewer when the project has a second maintainer.

## Files To Touch

- `package.json`, its `exports`, and the lockfile
- public declarations and documentation
- `CHANGELOG.md` and the release notes
- a clean consumer project for the test

## Steps

1. Classify the changes in exports, declarations, errors, side effects and platform support. An incompatible change needs a major version.
2. Move the entries from `Unreleased` to the version and the date.
3. Confirm that `exports` lists every documented path and no internal one.
4. Run `npm ci` and `npm run verify` on the pinned Node.js.
5. Build once. Create the package and read its file list:

   ```bash
   npm pack --dry-run
   npm pack
   ```

6. Install the file in the clean consumer. Import every documented path and run the type check.
7. Push the tag. The `package` job of [the release workflow](../templates/github-workflows-release.yml) stages the version with trusted publishing. A maintainer approves it with 2FA.
8. Install the published version in the consumer. If the repository and the package are public, check the provenance in the registry. Otherwise record the commit and the checksum in the release notes.

If a release fails halfway, publish a new patch version. A published version cannot be replaced.

## Invariants To Preserve

- The package comes from the verified commit.
- The version, tag, changelog and registry agree.
- The package contains no secret, fixture, local file, unwanted source map or private type.
- Code from a fork never gets a credential.

## Proof

- The gate passed on the release commit.
- The consumer works with the packed file and with the published version.
- The registry shows the provenance, or the notes contain the commit and the checksum.
- The notes name breaking, operator-visible and security changes.
