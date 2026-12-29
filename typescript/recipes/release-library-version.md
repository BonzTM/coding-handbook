# Recipe: Release A Library Version

Use this when you publish a package. The [release checklist](../checklists/release.md) is the gate.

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
8. Install the published version in the consumer. Check the provenance in the registry.

If a release fails halfway, publish a new patch version. A published version cannot be replaced.

## Invariants To Preserve

- The package comes from the verified commit.
- The version, tag, changelog and registry agree.
- The package contains no secret, fixture, local file, unwanted source map or private type.
- Code from a fork never gets a credential.

## Proof

- The gate passed on the release commit.
- The consumer works with the packed file and with the published version.
- The registry shows the revision and the provenance.
- The notes name breaking, operator-visible and security changes.
