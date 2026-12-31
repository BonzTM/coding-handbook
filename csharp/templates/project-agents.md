<!--
Destination: AGENTS.md at the repository root. It holds only what is specific to
this project. When you copy it by hand, delete the regions that the project does
not need, and the region comments.
-->

# AGENTS.md - <project-name> Contract

Read this file first. The rules live in the [C# handbook](<HANDBOOK_URL>/AGENTS.md). This file can add a rule, but it cannot weaken one.

## Purpose

<One sentence: what this project does, and for whom.>

## Repo-Wide Invariants

- `<App>.Api` is the host. `Program.cs` wires the process and holds no business rules.
<!-- region service -->
- Only `Program.cs` refers to `<App>.Infrastructure`. `verify.ps1` compiles the API without it.
- `<App>.Core` checks the role and takes the tenant from the caller. A resource of another tenant is "not found".
<!-- endregion -->
<!-- region http -->
- Errors, lists, money, enum values and idempotent writes follow the [HTTP contract](<HANDBOOK_URL>/../platform/http-contract.md). `api/openapi.json` is the contract of this service.
<!-- endregion -->
<!-- region worker -->
- The inbox entry, the change and the outgoing event share one transaction. Events follow the [event contract](<HANDBOOK_URL>/../platform/events.md).
<!-- endregion -->
<!-- region database -->
- Only `--migrate` changes the schema. The previous version of the application must run against the new schema.
<!-- endregion -->
- <A rule that only this project has. Delete the line if there is none.>

## Change Routing

| If you change... | Start in | Read first |
|---|---|---|
| start, wiring, stop | the `Program.cs` of `<App>.Api` | [project-setup.md](<HANDBOOK_URL>/foundations/project-setup.md) |
<!-- region http -->
| an endpoint or a wire type | `src/<App>.Api/Endpoints/`, `Contracts/`, `api/` | [add-http-endpoint.md](<HANDBOOK_URL>/recipes/add-http-endpoint.md) |
<!-- endregion -->
<!-- region grpc -->
| an RPC or a message | `api/`, `src/<App>.Api/Grpc/` | [add-grpc-method.md](<HANDBOOK_URL>/recipes/add-grpc-method.md) |
<!-- endregion -->
<!-- region worker -->
| an event | `contracts/events/`, `src/<App>.Core/Events/` | [add-event-consumer.md](<HANDBOOK_URL>/recipes/add-event-consumer.md) |
<!-- endregion -->
<!-- region database -->
| a table or a query | `src/<App>.Infrastructure/Data/` | [add-migration.md](<HANDBOOK_URL>/recipes/add-migration.md) |
<!-- endregion -->
<!-- region package -->
| the public API | `src/<App>/` | [release-library-version.md](<HANDBOOK_URL>/recipes/release-library-version.md) |
<!-- endregion -->
| a configuration key | the options class, `appsettings.json`, [README.md](README.md) | [add-config-key.md](<HANDBOOK_URL>/recipes/add-config-key.md) |
| a dependency | `Directory.Packages.props` | [bump-dependency.md](<HANDBOOK_URL>/recipes/bump-dependency.md) |

For every other change, use the routing table of the handbook.

## Baseline Verification

```powershell
pwsh ./verify.ps1                # offline
pwsh ./verify.ps1 -Integration   # with real dependencies; needs Docker
```

A change is done when both pass. For a change of behavior, also use the running program with the `verify` skill of this project. List what you did not verify. See the [rules of evidence](<HANDBOOK_URL>/../platform/process/agent-verification.md#rules-of-evidence).
