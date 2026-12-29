# Dependency Upgrade Checklist

The regular pass over all updates. [bump-dependency.md](../recipes/bump-dependency.md) has the steps for one package.

## Each Month

- [ ] Go through the open pull requests of [Dependabot](../templates/dependabot.yml). Do not let them wait for an incident.
- [ ] Merge the grouped minor and patch updates after you read the lock files.
- [ ] Give each major version its own pull request, with its changelog and a reason.
- [ ] Update `global.json` in its own pull request. New analyzer findings appear there.
- [ ] Update the image digests and the actions.
- [ ] Look for packages without a release for a long time, or with a new license.

## Each Year

- [ ] Move to the new .NET within one quarter of its release ([0001](../decisions/0001-current-stable-dotnet.md)). Read the breaking changes that the record links.
- [ ] Update PostgreSQL and the broker while their versions still have support. Test a restore on the new version.

## For Every Update

- [ ] The complete gate passes, also for a robot.
- [ ] No floating version, no local package source and no `VersionOverride`.
- [ ] No automatic merge for the SDK, the target framework or a major version.

## Verification

```powershell
gh pr list --label dependencies --state open
dotnet list package --outdated
dotnet list package --vulnerable --include-transitive
pwsh ./verify.ps1 -Integration
```
