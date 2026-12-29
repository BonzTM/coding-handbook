# Recipe: Deprecate And Remove A Contract

Use this for an HTTP, event, library, configuration or storage contract. Rules: [contracts and compatibility](../foundations/contracts-and-compatibility.md).

## Files To Touch

- the schema, the package exports or the migration
- the producer, the consumers and the fixtures
- telemetry of the use, changelog, migration guide and release notes
- an issue for the removal, and an [ADR](../decisions/architecture-decision-records.md) for the break

## Steps

1. List every producer and consumer that deploys on its own.
2. Record the owner, the announcement date, the earliest removal date, the condition for the removal, the telemetry and the migration path.
3. Add the new shape beside the old one. Never change a meaning in place.
4. Support both directions: old producer with new consumer, and the reverse.
5. Mark the old shape as deprecated: `deprecated` in OpenAPI, `@deprecated` in JSDoc.
6. Measure the use, without IDs as attributes.
7. Move your consumers. Tell the external owners.
8. Wait until the date has passed **and** the use is zero.
9. Remove the code, schemas, tests, flags, telemetry and documents. For storage, follow the four releases of the [operations contract](../../platform/operations.md#data).

```bash
npm test -- <contract-suite>
npm run verify
npm pack --dry-run    # for a library
```

## Invariants To Preserve

- Both versions work during a rollout and a rollback.
- The migration skips no authorization, validation or retention rule.
- A date alone never causes the removal.
- A new ADR supersedes the old one. Nobody rewrites history.

## Proof

- Fixtures cover each supported version and an added property.
- Tests cover both mixed directions.
- The telemetry shows no use for the agreed time.
- For a library, a consumer imports the packed file.
- `npm run verify` is green after the removal.
