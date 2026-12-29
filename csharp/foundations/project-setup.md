# Project Setup

The shape of a repository and its build policy.

## Default Approach

Create a repository with [new-project.ps1](../templates/README.md#create-a-project). It installs the files below, and its first gate is green. Do not build the tree by hand.

| Shape | Projects |
|---|---|
| service or worker | a host (`<App>.Api`), `<App>.Core`, `<App>.Infrastructure`, and the tests |
| library | one project and one test project |
| command line | `<App>.Cli`, `<App>.Core` and the tests |

A smaller shape needs a note in the README.

### Preferred Tree

```text
orders/
  Orders.slnx               the only solution
  global.json               the SDK and the test runner
  Directory.Build.props     framework, analyzers, lock files, audit
  Directory.Packages.props  every package version
  ApiBoundary.targets       the second build of the host without Infrastructure
  nuget.config              the package source
  .editorconfig .gitattributes .gitignore .dockerignore
  verify.ps1  Makefile      the gate
  Dockerfile  docker-compose.yml  k8s/
  db/roles.sql              the database user of the application
  LICENSE  README.md  AGENTS.md  CHANGELOG.md
  api/                      the published contract
  src/
    Orders.Api/             Program.cs, Endpoints/, Contracts/, Telemetry/
    Orders.Core/
    Orders.Infrastructure/  Data/, Clients/, Messaging/
  tests/
    Orders.UnitTests/         no network, no Docker
    Orders.IntegrationTests/  containers, with -Integration
```

[shared-constructs.md](shared-constructs.md) says what each folder owns, and [solution-and-project-design.md](solution-and-project-design.md) says who may reference whom.

### Thin Program.cs

`Program.cs` reads as a list of what the service consists of. Each project offers its registration as an extension method (`AddOrdersCore()`, `AddOrdersInfrastructure()`, `AddServiceTelemetry()`). Copy [Program.cs](../reference/exampleservice/src/Orders.Api/Program.cs) of the reference. `--migrate` applies the migrations and ends ([database.md](../services/database.md#migrations)).

### SDK And Solution

- `global.json` pins the SDK. `rollForward: latestFeature` takes patches and feature bands, and refuses another major version.
- Use the current stable .NET, STS or LTS. An older one needs an ADR ([0001](../decisions/0001-current-stable-dotnet.md)).
- Keep one `.slnx`. Generate a `.sln` only for a tool that cannot read it.

### Build Policy

| Rule | Set in |
|---|---|
| framework, nullable, implicit usings, warnings as errors | `Directory.Build.props`. A project does not override it. |
| one version for each package | `Directory.Packages.props`. A `.csproj` has no `Version`. |
| `packages.lock.json` for each project, locked restore in the gate | `Directory.Build.props` |
| one package source with source mapping | `nuget.config`. A feed of the machine is never used. |
| vulnerability audit | `Directory.Build.props` ([linting.md](../quality/linting.md#nugetaudit-the-supply-chain-gate)) |

- Exact versions exist only in the templates and in the references. Do not write one into prose.
- Build and publish releases with `-c Release`.
- Native AOT and ReadyToRun need an ADR with a measurement.

### Tools

- Put command-line tools such as `dotnet-ef` into the tool manifest: `dotnet new tool-manifest`, then `dotnet tool install`. `dotnet tool restore` gives everyone the same version.
- The gate needs only the SDK, PowerShell, the manifest and the locked packages. Never a tool that is installed globally.

### License And Headers

- Choose a `LICENSE` on the first day: the standard of the organization, or an open-source license for published code. Another choice needs an ADR.
- Do not add a header to each file. When a policy demands it, use `// SPDX-License-Identifier: <id>` in every file, and check it in the gate.
- Check the license of each new package against the way you ship ([framework-selection.md](../decisions/framework-selection.md)).

## Common Mistakes And Forbidden Patterns

- A `Version` in a `.csproj`.
- A `Program.cs` that grows into the service.
- A project named `Common` or `Shared`.
- A `.sln` and a `.slnx` that somebody keeps in step by hand.
- A build step that needs a global tool or Bash.
- A license that was copied without a decision.

## Verification And Proof

- `new-project.ps1` ends with `verify: OK`.
- A fresh clone passes `pwsh ./verify.ps1` on three systems.
- Every project is in the `.slnx`. `dotnet sln list` shows it.
- Every placeholder that the command listed has a value.
