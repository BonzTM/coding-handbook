# CI And Release

One gate, one artifact, one record of how it was made.

## Default Approach

Run the same gate locally and in CI. Then release the artifact that passed it.

### Gate

- `npm run verify` runs the format check, lint, type check, tests, audit and build, and stops at the first failure. Run `npm ci` before it. It fails when the manifest and the lockfile disagree.
- `npm run test:integration` is a separate required job, because it needs Docker. It builds first, then tests `dist/` as a process against a real PostgreSQL.
- Copy [the CI workflow](../templates/github-workflows-ci.yml). Its third job starts the container and calls the probes.
- CI calls the npm scripts. It repeats no command.

### CI Environment

- `setup-node` reads `.nvmrc`. Pin every action to a full commit SHA with a version comment. Pin the runner and the images.
- Grant each job the least permission. Give it a timeout and a concurrency group.
- Cache npm downloads in CI only. The result must be the same without the cache. A release job uses none, because another job could write to it.

### Dependency Updates

- Copy [dependabot.yml](../templates/dependabot.yml). It covers npm, actions and images, waits three days for a new version like `.npmrc`, and groups packages that must move together. Review a major version and a security fix on their own.
- Each update gets the same gate and review as other changes. Read the lockfile, install scripts, license, maintenance, advisories, Node.js support and changelog.
- An automatic merge needs a written policy. It never skips the audit.

### Versions And Changelog

- An application release has a version and a source revision. A library follows semantic versioning. A breaking export, declaration, behavior or platform change needs a major version.
- Keep `CHANGELOG.md` in the form of [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
- Record everything that an operator sees: configuration, secrets, ports, migrations, resources, contracts, replays, timeouts, defaults and manual steps. A breaking change includes the migration and its time window.

### Release

The [operations contract](../../platform/operations.md#release-evidence) owns the evidence. Copy [the release workflow](../templates/github-workflows-release.yml).

- Release only a commit that passed both suites. `release-version.mjs` compares the tag with the package version.
- In a suite, create the service with `new-project.mjs --suite`. It sets the tag filter, the folder and the image name of the [suite rules](../../platform/suite.md#ci-and-release).
- **Image:** build once, push by digest, scan, attest, then add the version tag. A failed scan leaves no tag. Promote the digest through a controlled stage with smoke tests and a condition that stops it.
- **Package:** inspect `npm pack` and install the file in a clean consumer. Then publish as [security.md](security.md#dependencies) describes.
- The `image` job runs in the environment `release`, and the `package` job in `npm`. Create both with a rule for the release tags, and with a reviewer when the project has a second maintainer. A pull request from a fork never reaches it. Publish and deploy actions leave an audit trail.
- An urgent fix keeps the gate and the evidence. Publish the advisory after the fixed version is available.

### Rollback

- Each release names the previous digest and says whether configuration, schema, messages, caches and external effects still fit it. See [deployment](deployment.md#rollback).
- After a rollback, check the symptoms, the data, the queues, the migrations and the running version.
- When the gate missed the defect, record the incident and improve the gate.

## Common Mistakes And Forbidden Patterns

- `npm install` in CI.
- A build for each environment, or a tag that moves.
- An integration suite that somebody turned off.
- An operator-visible change that the changelog does not mention.

## Verification And Proof

- A clean checkout passes both suites on the pinned release.
- The digest leads to the revision, the lockfile, the provenance and the scan.
- The packed library works in a clean consumer.
- A rollback exercise covers the artifact, configuration, schema, messages and caches.

Related: [deployment](deployment.md), [security](security.md), and [git workflow](../../platform/process/git-workflow.md).
