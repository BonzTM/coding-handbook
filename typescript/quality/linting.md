# Linting

ESLint for correctness and Prettier for layout.

## Default Approach

Both run in CI and fail on any warning. Copy [eslint.config.mjs](../templates/eslint.config.mjs) for a backend. A React application copies [its own config](../reference/examplefrontend/eslint.config.mjs), which adds the hooks and accessibility rules. A repository with both limits the frontend block to the frontend root.

### Required Rules

The flat configuration applies `strictTypeChecked` and `stylisticTypeChecked`. Keep these rules on:

- `no-floating-promises` and `no-misused-promises`, with the check of callbacks that must return void. Wrap an async event handler so that somebody sees its failure.
- `switch-exhaustiveness-check`
- the `no-unsafe-*` family, `no-explicit-any` and `no-non-null-assertion`
- `no-unnecessary-condition`, `await-thenable` and `consistent-type-imports`

### Imports

`npm run lint` also runs the [import check](../foundations/module-design.md#boundary-enforcement). It rejects cycles, also through types, and a core module that imports an adapter. For a library, reject a deep import that `exports` does not list.

### React

- Keep the recommended rules of `eslint-plugin-react-hooks`. Never suppress a dependency to keep the shape of an effect.
- An accessibility finding blocks the merge. A suppression needs an equivalent alternative and a test of it.

### Scope

- Lint source, tests, scripts and configuration. Give each file pattern its own globals: no browser globals in a backend, no Node.js globals in browser code.
- Use typed rules only for files that a `tsconfig.json` includes. Turn them off explicitly for the other JavaScript files.
- Ignore generated files, coverage, dependencies and `dist/` by an explicit pattern. The generator and the build check generated code.
- Use `projectService`, not a list of projects.

### Suppressions

1. Fix the design first.
2. Suppress the exact rule on the smallest line.
3. Write the invariant above it.

A temporary exception for a dependency or generated code names an owner and an issue. Use `@ts-expect-error` only in a [negative type test](../foundations/type-system.md#negative-proof).

### Speed

- ESLint is not the compiler. Keep the type check as its own command.
- The editor and CI use the same configuration and the local tool versions.
- Measure before you split the configuration or drop typed rules. A cache is for local runs. CI starts without one.

## Common Mistakes And Forbidden Patterns

- `eslint-disable` without a rule or for a whole file, `@ts-ignore`, or a rule that only warns.
- `.eslintrc`, or layout rules in ESLint.
- A promise rule that is weaker for callbacks.
- A hooks or accessibility rule that is off for the repository.

## Verification And Proof

- `npm run format:check`, `npm run lint` and `npm run typecheck` pass in a clean checkout.
- After a change of the rules, prove that lint rejects a floating promise, a misused callback, a missing case, a cycle and an adapter import in core. For React, add an invalid hook and an inaccessible element.
- A search finds no broad or unexplained suppression.

Related: [type system](../foundations/type-system.md), [shared configs](https://typescript-eslint.io/users/configs/), [typed linting](https://typescript-eslint.io/getting-started/typed-linting/), and [jsx-a11y](https://github.com/jsx-eslint/eslint-plugin-jsx-a11y#shareable-configs).
