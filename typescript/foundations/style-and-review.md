# Style And Review

Readable code and a review that finds defects.

## Default Approach

Prefer obvious code, focused functions, explicit failure and automation.

### Format And Names

- Prettier owns the layout. ESLint owns correctness. Do not discuss either in a review.
- Use `camelCase` for values and functions, `PascalCase` for types and components, `UPPER_SNAKE_CASE` for true constants, and `kebab-case` for files.
- A boolean is a predicate. A function is an action. Put the unit and the domain meaning in the name.
- Use no `I` prefix, no Hungarian notation, and no abbreviation that the [glossary](../glossary.md) does not define.

### Functions

- One responsibility for each function. Aim for at most 30 logical lines. More than 60 needs a reason in the review. A lower line count does not justify two responsibilities in one function.
- Use guard clauses. Separate the orchestration from parsing, authorization, calculation, mapping and persistence.
- Pass dependencies in. Return a value or a typed failure. Change no hidden state.
- Bound every loop and all external work. Prefer plain control flow to recursion, long chains and metaprogramming.

### Comments

- A comment gives a reason, an invariant or a consequence that the code cannot show. Delete one that repeats the code. A comment does not excuse an unsafe assertion.
- JSDoc on an exported library API covers behavior, unclear parameters, failures, cancellation, side effects and compatibility. Compile its examples when practical.
- A TODO names an owner or an issue, and the condition that removes it.

### Review Order

1. Check the contract and the architecture.
2. Check correctness, security, privacy and failure behavior.
3. Check bounds, observability, tests and maintainability.
4. Read the lockfile, generated files, schemas, migrations and the changelog as part of the change.
5. Confirm that configuration, contracts and documents moved with the behavior.

Ask for proof at the changed boundary. A green suite does not replace a missing negative test. The [checklist](../checklists/pr-review.md) lists the items.

The rules for a suppression are in [linting.md](../quality/linting.md#suppressions).

## Common Mistakes And Forbidden Patterns

- A refactoring that hides the requested change.
- A public failure that no document mentions.
- A review of the happy path or the total coverage only.

## Verification And Proof

- Prettier, ESLint and the type check pass without a warning.
- Every function above the target has a reason.
- The API documentation matches the exports and the tests.

Related: [module design](module-design.md) and [git workflow](../../platform/process/git-workflow.md).
