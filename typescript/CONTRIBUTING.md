# Contributing To This Handbook

> **Handbook-maintenance document.** This governs changes to the handbook, not to application repositories.

The [root guide](../CONTRIBUTING.md) sets the length and the style.

## Default Approach

A change is correct only when the contract, the topic page, the recipe, the template and the reference still agree.

### Where A Rule Lives

- [AGENTS.md](AGENTS.md) holds the invariants and the routing. Do not weaken it in passing.
- `foundations/`, `services/`, `quality/` and `operations/` hold the rules of one topic. Each rule has one page. Other pages link to it.
- [maintainer-reference.md](maintainer-reference.md) holds the reasons that connect the topics.
- A value that several languages share belongs to [platform](../platform/AGENTS.md).

### Page Shapes

- **Topic page:** title, purpose, `## Default Approach`, `## Common Mistakes And Forbidden Patterns`, `## Verification And Proof`, related links.
- **Recipe:** Files To Touch, Steps, Invariants To Preserve, Proof, with commands that work when you paste them.
- **Checklist:** `- [ ]` boxes that point to evidence.
- **Template:** a skeleton with `<PLACEHOLDER>` tokens. Use `<HANDBOOK_URL>` for the address of the handbook.

### Keep The Sync Surfaces In Sync

| When you change | Also change |
|---|---|
| an invariant | the topic page, the recipe, the template, the references, and an [ADR](../platform/process/decision-records.md) |
| a recipe that adds a rule | the routing row |
| a routing row | nothing, but its files must exist |
| a file in `recipes/`, `checklists/`, `templates/` or `decisions/` | the index of that folder |
| `service-error.ts`, the logger, the shutdown or the probes of one backend reference | the same file in the other one |
| a tool file, `Dockerfile`, `docker-compose.yml`, `package.json` or `src/main.ts` of [exampleservice](reference/exampleservice/) | the template with the same content |
| `database/local-users.sql`, `src/db/pool.ts`, `src/db/database-check.ts`, `src/db/transaction.ts`, `src/testutil/database-proxy.ts` or `src/testutil/postgres.ts` of one backend reference | the same file in the other one |
| `check-imports.mjs`, `release-version.mjs`, `migrate.mjs`, `.nvmrc`, `.npmrc` or `Makefile` | every reference and the template. The same applies to `.editorconfig` and `.prettierrc.json` |
| `platform/local-identity/` | [the copy in exampleservice](reference/exampleservice/local-identity/), in which `orders` is `widgets` |
| `tolerant-enum.ts` of the frontend or the worker | the same file in the other one |
| a template destination | the index in [templates/README.md](templates/README.md). [new-project.mjs](templates/new-project.mjs) reads it. |
| a version | its [home](templates/README.md#version-homes) only |
| a platform fixture | nothing here. Copy it from `platform/fixtures/`. |

An invariant changes only after its ADR is accepted. Use [adr-template.md](templates/adr-template.md).

### Prove It

Run the root checks for this handbook. They install, verify and bootstrap every reference and compile the templates:

```bash
./verify typescript
```

After a change of the templates or the generator, also create a project of each shape and run its gate, as [the new-project checklist](checklists/new-project.md) says.

## Common Mistakes And Forbidden Patterns

- A changed page whose template or reference still does the old thing.
- A new kind of page, or the voice of a tutorial.
- A version, flag, key, command or address that nobody checked against the official documentation.
- A test tool that decides how production modules resolve.
- A gate that you report as passed but did not run.

## Verification And Proof

- `./verify typescript` is green. It also checks the links, the indexes and the routes.
- Each project shape passes its own gate.
- A fact about a tool links to its current official documentation.
- The pull request follows [git-workflow.md](../platform/process/git-workflow.md).
