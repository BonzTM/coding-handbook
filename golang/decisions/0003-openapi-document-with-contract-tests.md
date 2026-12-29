# 0003. Write The OpenAPI Document And Test The Server Against It

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

The [HTTP contract](../../platform/http-contract.md#versions-and-compatibility) requires an OpenAPI document for every API. The document and the server must not drift.

## Decision

We write `api/openapi.yaml` by hand, commit it, and validate every response of the handler tests against it with `kin-openapi`. `oasdiff` compares it with the main branch.

## Consequences

- **Good:** The handlers stay plain `net/http`. The validator is a test dependency only.
- **Good:** The document exists before the code, so a client team can start.
- **Bad:** A route without a test has no check. The definition of done requires a test for each route.
- **Review when:** the number of routes makes the mapping code a burden.

## Alternatives

- **Generate the server from the document (`oapi-codegen`):** good for a large API. It adds generated types and a second layer of handlers. Choose it with an ADR in the project.
- **Generate the document from the code:** the contract then changes by accident.
