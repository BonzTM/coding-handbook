# Shared Constructs

When code may be shared, and where it lives.

## Default Approach

Share only a stable concept that has an owner and at least two real consumers.

### Ownership

- Keep code with the feature that owns its meaning. Copy a small, volatile helper instead of sharing it.
- Share it when the behavior, the words and the lifecycle are the same for each consumer.
- A shared module states its owner, consumers, behavior and allowed dependencies.

### Shape

- Good candidates are small: a clock, an ID constructor, a result type, pagination bounds, a logger interface or an outbound-client policy.
- Prefer functions and readonly values. A class needs identity, a lifecycle or private mutable state.
- Shared code depends inward and exposes no framework type. An error code knows no HTTP status.

### Ports

- Define a port where the consumer needs it. The adapter implements it, and composition connects them. Do not collect interfaces in a separate package.
- Logging, HTTP, telemetry and configuration stay in their own modules. Core gets only the behavior that it needs.

### Test Utilities

- Put builders, fake clocks, controlled promises and fixtures in `src/testutil`. Production code never imports it, and the build excludes it.
- A builder returns a valid object and accepts overrides.
- A fake behaves like the real thing. Do not script call orders.

### Packages

A shared npm package needs its own owner, versions, compatibility, release, security and consumer tests. Avoiding a copy is not a reason. A workspace or a package across repositories needs an [ADR](../decisions/architecture-decision-records.md).

## Common Mistakes And Forbidden Patterns

- A `utils`, `common` or `helpers` module.
- A shared constant with a different meaning for each caller.
- A base class or generic repository for unrelated domains.
- A transport DTO that two services use as a domain model.
- A global mutable singleton for convenience.

## Verification And Proof

- The pull request names the owner and two consumers.
- The import check finds no cycle.
- Tests run without process-global state.
- A package has proof of install, versioning, rollback and consumers.

Related: [module design](module-design.md) and [type system](type-system.md).
