# Checklist: Dependency Upgrade

Use this with [the recipe](../recipes/bump-dependency.md). An update from a bot needs the same evidence.

## Scope

- [ ] The change records both versions, the reason, and whether the dependency is direct.
- [ ] Somebody read the release notes, the migration guide, the advisories, and the supported Node.js, ESM, browser and peer versions.
- [ ] Maintenance, license, install scripts, native binaries and new transitive packages are acceptable.
- [ ] A major version or a new architecture has answers to the [framework questions](../decisions/framework-selection.md), and an ADR where one is necessary.
- [ ] A security fix states how reachable the defect is. It skips no check.

## Change

- [ ] `package.json` has the exact version. npm wrote the lockfile.
- [ ] The diff contains no unexplained package and no other runtime, module or build change.
- [ ] The adapter still validates, cancels and maps errors.
- [ ] A deprecated call or a temporary shim has an owner and a removal condition.

## Proof

- [ ] `npm ci` changes no file. `npm ls <package>` shows the version and no peer conflict.
- [ ] `npm run verify` is green on the pinned Node.js. An audit exception is recorded.
- [ ] Tests at the boundary pass, also the negative ones.
- [ ] The affected artifact works: image, packed library, browser bundle or PostgreSQL suite.
- [ ] The rollout, the rollback, the person who watches it and the observation time fit the risk.
