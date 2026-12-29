# Framework Selection

The default stack, and what a new dependency must prove.

## Default Approach

The defaults are mandatory for a new project until an accepted ADR says otherwise. An existing repository keeps its stack, unless the task is a migration.

Do not add a second validator, logger, HTTP client, test runner, state cache or persistence layer. A framework object stops at its adapter. Core receives typed values and narrow ports.

### Before You Add A Dependency

Answer these questions in the pull request. Popularity is not an answer.

1. Which problem can neither the platform nor a current dependency solve safely?
2. Is the package maintained, licensed, typed, ESM-compatible, and ready for the pinned Node.js or the supported browsers?
3. Which transitive packages, install scripts, binaries, permissions and advisories come with it?
4. How do you test, observe, upgrade and remove it?
5. Can you reverse the choice? If not, link the accepted ADR.

Read the lockfile diff.

## Default Choices By Concern

| Concern | Default | Use something else when |
|---|---|---|
| runtime | the newest Node.js line with LTS status | the organization requires another runtime, and its compatibility is proven |
| compiler | current stable TypeScript for types and backend output; a second package serves ESLint ([ADR 0002](0002-typescript-7-side-by-side.md)) | a frontend tool emits; `tsc --noEmit` still checks the types |
| modules | ESM; `NodeNext` in a backend, bundler resolution in a frontend | consumers of a library need another format, with an ADR and export tests |
| packages | npm with one lockfile | several packages have a measured install or isolation problem: pnpm, with an ADR |
| HTTP | Fastify with the Zod type provider: plugin scopes, hooks, `inject()` tests and Pino | inherited middleware or the platform needs Express 5 |
| HTTP hardening | `@fastify/rate-limit`; three response headers in one hook | the service returns HTML: add `@fastify/helmet` |
| API document | `@fastify/swagger` from the route schemas | a contract file already controls the service |
| validation | Zod | a JSON Schema controls the contract and the generation is proven |
| access tokens | `jose` with an owned key cache ([ADR 0003](0003-jose-access-tokens.md)) | an existing service already meets the same contract |
| logs | Pino | the host needs another output; keep the injected logger |
| telemetry | OpenTelemetry `NodeSDK` for traces and metrics over OTLP. Its logs signal is still in development. | the platform needs a compatible exporter |
| SQL | `pg`, handwritten SQL, Zod rows | many queries are composed from parts: Kysely |
| ORM | none | Prisma or TypeORM is worth its schema ownership, generated code, migration coupling and hidden queries, with an ADR |
| migrations | `node-pg-migrate` in its own job | the platform already has a PostgreSQL migrator |
| broker | the [event contract](../../platform/events.md#broker) decides | the specification names another broker |
| tests | Vitest in backend and React ([ADR 0001](0001-vitest-test-runner.md)) | an existing repository keeps its runner until a planned migration |
| component tests | React Testing Library with user-event | only a real browser shows the behavior |
| browser tests | Playwright with `@axe-core/playwright` for a few critical journeys | |
| HTTP fakes | MSW in a frontend, a local server in a backend | a contract test needs a real sandbox |
| server state | TanStack Query | there is no remote state |
| client state | the component, then lifted state, then a narrow context | complex client-only transitions need a state machine or Redux, with an ADR |
| routing, build | React Router and Vite | the chosen framework controls them |
| containers | multi-stage image, Debian slim or distroless, non-root | every native dependency supports musl, and the size matters: Alpine |

[Version homes](../templates/README.md#version-homes) says where the exact versions are.

### Why SQL Without A Builder

Handwritten SQL shows the indexes, the locks and the plan. Parameters keep a value out of the syntax, and Zod keeps an unproven row out of core. Prisma and TypeORM bring a large abstraction and decide about the schema and the queries. Fewer lines alone do not justify that.

### gRPC

This handbook does not cover gRPC. The [suite rules](../../platform/suite.md#calls-between-services) make HTTP the default between services. When an internal call needs streaming or a strict schema, write that service in Go, C# or Python. Their handbooks have a gRPC page and a tested reference.

The reason: gRPC in Node.js adds a second server, code generation and its own interceptors for authentication, deadlines and telemetry. No reference here proves that combination. A TypeScript service that must serve or call gRPC needs an ADR and its own tests.

## Common Mistakes And Forbidden Patterns

- Two tools for one concern without a migration plan.
- Express because it is familiar.
- Redux for data that TanStack Query owns.
- A workspace for one deployable.
- A claim about speed without a benchmark of the real workload.

## Verification And Proof

- `npm run verify` passes with one package manager and one lockfile.
- Somebody reviewed `npm ls --all` and the lockfile diff.
- The answers above are recorded.
- A narrow adapter holds the dependency, with negative tests.
- An exception has an accepted ADR with a migration and a rollback.

Related: [Fastify type providers](https://fastify.dev/docs/latest/Reference/Type-Providers/), [Node.js releases](https://nodejs.org/en/about/previous-releases), [OpenTelemetry status](https://opentelemetry.io/docs/languages/js/), and [node-pg-migrate](https://www.npmjs.com/package/node-pg-migrate).
