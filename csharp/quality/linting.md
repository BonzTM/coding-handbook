# Linting

Which analysis runs, how strict it is, and how to suppress a finding. **The build is the linter.** No other tool is necessary.

## Default Approach

[Directory.Build.props](../templates/Directory.Build.props) sets the policy for every project:

| Property | Effect |
|---|---|
| `AnalysisLevel=latest-all` | every rule of the SDK is on, also the ones that are off by default |
| `EnforceCodeStyleInBuild=true` | a style rule fails the build and not only the editor |
| `TreatWarningsAsErrors=true` | every warning is an error, in Debug too |
| `GenerateDocumentationFile=true` | IDE0005 (unused `using`) works in the build only with it |

- The severity of a rule lives in [.editorconfig](../templates/.editorconfig) and nowhere else. One file then shows the complete policy.
- The analyzers come with the SDK, so [global.json](../templates/global.json) pins them. A new SDK can bring new rules. Repair the findings in the same pull request.
- `dotnet format --verify-no-changes` runs before the build. A build failure is then a defect and not white space. Run `pwsh ./verify.ps1 -Stage format -Fix` to repair the format.
- Analyze the test projects too. Only the documentation rules are off there.

### What The Rules Protect

| Rules | Finds | Page |
|---|---|---|
| CA2016, CA1849, CA2012, CA2200 | a token that is not passed on, a blocking call, a lost stack trace | [cancellation-and-async.md](../foundations/cancellation-and-async.md) |
| CA2000, CA1001, CA2213 | a missing `Dispose` | [testing.md](testing.md#resources-and-leaks) |
| CA2100, CA3xxx, CA5xxx | concatenated SQL, weak cryptography, unsafe input | [security.md](../operations/security.md) |
| CA1304, CA1305, CA1310 | an implicit culture | [cross-platform.md](../foundations/cross-platform.md) |
| CA18xx, for example CA1848 | slow patterns, a log call without `[LoggerMessage]` | [errors-and-logging.md](../foundations/errors-and-logging.md) |
| IDExxxx | naming, unused code, file-scoped namespaces | [style-and-review.md](../foundations/style-and-review.md) |
| CS86xx | a possible null | — |

- Do not answer a null warning with `!`. Check the value, or change the type. A `!` needs a reason that survives a review.
- CS1591 (missing XML comment) and CA2007 are off for a service and on for a library. `new-project.ps1` sets them.

### Suppression Policy

Suppress a finding only when it is wrong, not when it is inconvenient. Use the smallest scope, the rule ID and a reason:

```csharp
#pragma warning disable CA2000 // OrdersExport takes ownership and disposes the stream.
    var stream = File.OpenRead(path);
#pragma warning restore CA2000
```

- Use `[SuppressMessage]` with a `Justification` when a finding covers a complete member. Never use it for an assembly.
- Do not use `GlobalSuppressions.cs`. The reason is then far from the code, and nobody dares to delete it.
- `<NoWarn>` in a project file is forbidden. It has no reason and nobody sees it.
- The build does not find a suppression that is no longer necessary, because IDE0079 works only in an editor ([Microsoft](https://learn.microsoft.com/dotnet/fundamentals/code-analysis/style-rules/ide0079)). Look for it in a review.
- When the same false finding returns in several files, change the rule.

### Changing The Rule Set

- Change the template and this page together. The gate must pass.
- A stricter rule needs the class of defects that it finds. A weaker rule needs the evidence of the false findings.
- A second `.editorconfig` in a folder is for a special case only, for example tests or migrations.

### Considered And Excluded

| Package | Decision |
|---|---|
| StyleCop.Analyzers | No. The SDK and `dotnet format` cover its rules, and two authorities would disagree. |
| Roslynator | ADR. Most rules are suggestions. |
| SonarAnalyzer.CSharp | ADR, and only when the organization already uses SonarQube. |
| an analyzer for banned APIs | ADR, with the list of APIs and reasons |

### NuGetAudit: The Supply-Chain Gate

- `NuGetAuditMode=all` checks direct and indirect packages in every restore. A high or critical advisory fails it (NU1903, NU1904). The audit stage reports every severity.
- With locked restore, the checked packages are exactly the shipped ones.
- Repair a finding with an update ([bump-dependency.md](../recipes/bump-dependency.md)).
- When no fixed version exists and the code cannot reach the defect, add `<NuGetAuditSuppress>` with the URL of the advisory, a comment and an issue to remove it.
- Never use `NoWarn` for NU19xx, and never set the mode to `direct`.

## Common Mistakes And Forbidden Patterns

- A weaker setting for Debug. Warnings then collect.
- A pragma without an ID, a reason or a `restore`.
- A rule that is off everywhere because of one finding.
- The same pragma in many files, where the rule needs a change.
- A formatter that is installed on one machine.

## Verification And Proof

- `dotnet format --verify-no-changes` finds no difference.
- `dotnet build -c Release` ends without a warning.
- Every new suppression has an ID and a reason.
- Run `pwsh ./verify.ps1`.
