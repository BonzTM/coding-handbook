# 0005. Read Service Settings From The Environment Only

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

The handbook allowed flags and environment variables for the same setting, with the order "flags, environment, defaults". Every setting then had two names, two parsers and a precedence rule. The reference had a flag for the database address, and a password in a flag is visible in the process list. The [platform](../../platform/operations.md#configuration-names) names only environment variables.

## Decision

We read every setting of a service from environment variables. A flag of a service selects a mode, such as `-migrate`.

A CLI is different. Its flags are the input of the user, and they win over environment variables.

## Consequences

- **Good:** A setting has one name in the code, the manifest, compose and `.env.example`.
- **Good:** No secret can reach the process list.
- **Bad:** A developer cannot change one value with a flag. `NAME=value make run` does the same.
- **Review when:** a platform cannot set environment variables.

## Alternatives

- **Flags over variables:** it is convenient for one local start. The cost is above.
- **A configuration file:** it adds a format, a path and a mount. Secrets do not belong in it.
