# ADR-0001: Vitest Replaces Jest

- Date: 2026-12-29
- Owners: handbook maintainers
- Status: Accepted
- Supersedes: the Jest default in the first framework-selection document

## Context And Forces

The handbook ran tests with Jest and a Babel transform to CommonJS. Packages are ESM. On 2026-12-29 this blocked current versions:

- A new backend resolved `cookie` 2, which is ESM-only, through Fastify's `inject()`. Every transport test failed.
- MSW 3 and React Router 8 use `import.meta`. A CommonJS transform cannot express it.
- `jest-environment-jsdom` 30.5.2 pulled a `parse5` release with a high-severity advisory and had no fixed range.
- Babel 8 left invalid peer dependencies in the Jest tree.

Jest's ESM mode is [marked experimental](https://jestjs.io/docs/ecmascript-modules) and needs a Node flag.

## Decision

Use Vitest for unit, component, and integration tests in every package. Remove Jest and Babel.

## Alternatives Considered

### Jest With A Transform List

It works for services. It cannot load MSW 3 or React Router 8, and each new ESM dependency needs another entry.

### Jest With `--experimental-vm-modules`

It loads both packages. It depends on an experimental Node flag.

### `node:test`

It needs no dependency. It has no component-test ecosystem, so React would need a second runner.

## Consequences

- Positive: the same 58 reference tests passed unchanged. The install trees shrank by about half and reported no advisories.
- Positive: one runner still covers services and React.
- Negative: `vi` replaces `jest`, and asymmetric matchers are typed `any`, so typed lint requires a cast to `unknown`.
- Negative: Vite resolves imports that Node rejects. The built-artifact smoke test stays mandatory.

## Migration And Rollback

1. Replace imports from `@jest/globals` with `vitest`.
2. Replace `jest.fn` and timer calls with `vi`.
3. Delete the Jest and Babel files and packages.

To roll back, restore those files and pin the last CommonJS-compatible dependencies.

## Evidence And Revisit Trigger

- Evidence: [Vitest](https://vitest.dev/guide/), [MSW 3 release notes](https://github.com/mswjs/msw/releases/tag/v3.0.0), [React Router changelog](https://github.com/remix-run/react-router/blob/main/CHANGELOG.md).
- Revisit when: Vitest stops supporting the pinned Node or Vite line.
