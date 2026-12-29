# Recipe: Bump A Dependency

Use this to raise a package version, or to review the pull request of a robot.

## Files To Touch

- `Directory.Packages.props`
- every `packages.lock.json`, written by the tool
- the code that uses a changed API
- `CHANGELOG.md`, if an operator or a caller notices the change

## Steps

1. Read the changelog of every version between the old and the new one. For a major version, answer the questions for a [new dependency](../decisions/framework-selection.md) again.
2. Change the version in `Directory.Packages.props`. Then write the lock files:

   ```bash
   dotnet restore --force-evaluate
   ```

3. Read the difference of the lock files. It shows the indirect packages, which are often the larger change.
4. Repair the callers. Do not hide a break with `VersionOverride`.
5. Run the gate, and the integration suite when the package talks to something.
6. Update packages that belong together in one step, for example EF Core, Npgsql and the naming conventions.

## Invariants To Preserve

- One version for each package.
- No change of the SDK or the target framework in the same pull request, unless it is the subject.
- The pull request says why a major version is safe. A changed behavior or contract needs an ADR.
- A robot gets no shorter path.

## Proof

- `pwsh ./verify.ps1` passes. Its restore is locked and audited.
- `dotnet list package --vulnerable --include-transitive` finds nothing.
- `git diff -- Directory.Packages.props '*packages.lock.json'` contains only what you expected.
- The tests cover the part of the package that you use.
