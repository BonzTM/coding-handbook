# ADR-0003: jose Verifies Access Tokens

- Date: 2026-12-29
- Owners: handbook maintainers
- Status: Accepted
- Supersedes: the static token in the first service reference

## Context And Forces

The [security contract](../../platform/security.md#user-and-service-tokens) requires JWT access tokens from one OpenID Connect provider. The reference compared one shared static token, and the docs named no library.

## Decision

Services verify access tokens with `jose`. A small adapter owns the key cache.

## Alternatives Considered

### `@fastify/jwt`

It fits signing and verifying inside one service. Provider keys need an extra package.

### `createRemoteJWKSet` From `jose`

It refreshes keys only when a request finds them too old, so that request waits for the provider. Its limit on refreshes counts from the last success, so it does not limit attempts during an outage. The contract requires a refresh in the background and a limit on attempts. No setting gives either.

### A Gateway That Verifies Tokens

The contract requires each service to authenticate each request.

## Consequences

- Positive: `jose` has no dependencies and runs on Web Crypto.
- Negative: the project owns about 100 lines of key cache. The tests cover rotation, outage and flood.

## Migration And Rollback

Set `AUTH_ISSUER` and `AUTH_AUDIENCE`, then remove `AUTH_TOKEN`. There is no rollback to a static token.

## Evidence And Revisit Trigger

- Evidence: [jose documentation](https://github.com/panva/jose/tree/main/docs), and the tests in [token-authenticator.test.ts](../reference/exampleservice/src/lib/auth/token-authenticator.test.ts).
- Revisit when: `jose` refreshes keys in the background and limits failed attempts.
