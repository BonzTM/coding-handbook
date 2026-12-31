# AGENTS.md - <PROJECT_NAME>

Fast-path contract for this repository.

- Handbook: <HANDBOOK_URL>/AGENTS.md. It applies where this file is silent.
- Shape: <SERVICE_WORKER_CLI_LIBRARY_OR_FRONTEND>.
- Purpose: <ONE_SENTENCE_PURPOSE>.
- Owner: <OWNER>.

Replace `/typescript` with `/platform` in the handbook address for the contracts that all languages share: HTTP bodies, tokens, events, logs, metrics, ports and deadlines.

## Invariants

- One pinned Node release, npm, one package, committed lockfile, ESM only.
- Strict TypeScript. Zod parses every trust boundary. Requests are strict. Responses and events ignore unknown members.
- Dependencies point inward: `src/api -> src/core <- src/db`.
- Every external call has a time limit and a cancellation signal.
- Authentication is on by default. Authorization happens in the use case.
- PostgreSQL uses parameterized SQL, parsed rows and explicit migration jobs.
- React uses function components, semantic HTML and TanStack Query for server state.
- Project-specific: <PROJECT_INVARIANTS_OR_NONE>.

Delete the lines that do not apply to this shape.

## Change Routing

| Change          | Start in                            | Also update                         |
| --------------- | ----------------------------------- | ----------------------------------- |
| domain behavior | `src/core/`                         | tests and owning adapters           |
| HTTP            | `src/api/`                          | `api/openapi.yaml`, tests           |
| database        | `src/db/`, `migrations/`            | integration tests, rollout notes    |
| configuration   | `src/config/`                       | `.env.example`, deployment, runbook |
| frontend        | `src/features/`, `src/routes/`      | accessibility and behavior tests    |
| delivery        | `.github/`, `Dockerfile`, `deploy/` | changelog and rollback              |

## Verification

Run the narrow test first, then:

```bash
npm run verify
npm run test:integration   # when the project has it
```

For a change of behavior, also use the running program with the `verify` skill of this project. List what you did not verify. See the [rules of evidence](<HANDBOOK_URL>/../platform/process/agent-verification.md#rules-of-evidence).

Report exact failures. Never claim that a red gate is green.
