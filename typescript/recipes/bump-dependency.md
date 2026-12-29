# Recipe: Bump A Dependency

Use this for one upgrade of a direct dependency.

## Files To Touch

- `package.json` and `package-lock.json`
- the code and the tests at the boundary of the dependency
- the ADR, the changelog or the audit exception, when one applies

## Steps

1. Record the current version, the target, the reason, and the Node.js and ESM requirements.
2. Read the official release notes and the advisories. List the breaking changes.
3. For a major version, answer the questions of [framework-selection.md](../decisions/framework-selection.md) again.
4. Install the exact version:

   ```bash
   npm install --save-exact <package>@<version>
   ```

5. Read the manifest diff and the lockfile diff. Explain each new transitive package, install script, binary and license.
6. Update the adapter and its negative tests.
7. Run `npm ls <package>`, `npm ci` and `npm run verify` on the pinned Node.js.
8. Record an audit exception as [security.md](../operations/security.md#dependencies) says.

## Invariants To Preserve

- There is one lockfile, and `npm ci` does not change it.
- Direct versions are exact.
- No other upgrade or migration is part of the change.
- A new architecture needs an accepted ADR first.

## Proof

- Somebody reviewed `git diff -- package.json package-lock.json`.
- `npm ci` and `npm run verify` pass in a clean checkout.
- The tests of the boundary pass, also the negative ones.
