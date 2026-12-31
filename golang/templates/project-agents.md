<!-- Fill each <placeholder>. Then delete this comment. -->

# AGENTS.md - <app>

Rules for agents and reviewers in this repository. The [Go handbook](<HANDBOOK_URL>/AGENTS.md) governs everything that this file does not mention. This file can add a rule. It cannot weaken one.

## Purpose

<One sentence: what the project does.> Shape: <HTTP service, gRPC service, worker, CLI or library>.

## Project Rules

- <A rule that only this project has, such as a domain invariant or an external limit. Delete the line if there is none.>

## Change Routing

Find the row in the [handbook routing table](<HANDBOOK_URL>/AGENTS.md#change-routing), and read only the documents that it names. For a value that another service sees, such as a JSON body, an event, a log field or a port, also read the [platform contract](<HANDBOOK_URL>/../platform/AGENTS.md).

| Change | Code |
|---|---|
| process wiring, modes, shutdown | `cmd/<app>/`, `internal/runtime/` |
| domain rules, roles | `internal/core/` |
| routes, messages, status mapping | `internal/api/`, `api/` |
| SQL, migrations, transactions | `internal/db/` |
| settings | `internal/config/`, `.env.example` |
| logs, metrics, traces, readiness | `internal/telemetry/` |

## Verification

1. Run the narrowest test that proves the change.
2. Run `make verify`.
3. If the change touches SQL, run `make integration` with `TEST_DATABASE_URL`.
4. For a change of behavior, also use the running program with the `verify` skill of this project. List what you did not verify. See the [rules of evidence](<HANDBOOK_URL>/../platform/process/agent-verification.md#rules-of-evidence).
5. Report the commands and their results. If a check fails, fix it or say so.
