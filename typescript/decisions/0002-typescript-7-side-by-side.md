# ADR-0002: TypeScript 7 Compiles, TypeScript 6 Serves The Tools

- Date: 2026-12-29
- Owners: handbook maintainers
- Status: Accepted
- Supersedes: none

## Context And Forces

TypeScript 7 is the current stable compiler. Its package exposes no compatible JavaScript compiler API. With it installed as `typescript`:

- ESLint exits with an error, because typescript-eslint supports [versions below 6.1](https://typescript-eslint.io/users/dependency-versions/).
- `check-imports.mjs` fails with `ts.getParsedCommandLineOfConfigFile is not a function`.

## Decision

Install both, in the [layout that Microsoft documents](https://devblogs.microsoft.com/typescript/announcing-typescript-7-0/):

| Dependency name | Package | Used by |
|---|---|---|
| `@typescript/native` | `typescript` 7 | `tsc` for type checks and builds |
| `typescript` | `@typescript/typescript6` | ESLint and `check-imports.mjs` |

## Alternatives Considered

### Stay On TypeScript 6

It needs no alias. It leaves the build on the previous compiler.

### Use The TypeScript 7 Backend Of typescript-eslint

Its option is named `EXPERIMENTAL_backend`. The project says its [name and behavior can change in any release](https://typescript-eslint.io/blog/native-typescript-backends).

## Consequences

- Positive: builds use the current compiler, and typed lint keeps working.
- Negative: two compilers check the code. A syntax that only TypeScript 7 accepts fails in lint.
- Follow-up: update both aliases together.

## Migration And Rollback

To roll back, remove `@typescript/native` and pin `typescript` to version 6. The scripts do not change.

## Evidence And Revisit Trigger

- Evidence: both reference gates failed with TypeScript 7 alone and passed with this layout.
- Revisit when: typescript-eslint accepts TypeScript 7 as `typescript` without an experimental option. Then port `check-imports.mjs` to the new API and remove the alias.
