# Contracts And Compatibility

How HTTP, event, library and storage contracts change while versions overlap.

## Default Approach

Make each contract explicit, validate on both sides, and add instead of change.

### Sources

| Boundary | Controlling artifact |
|---|---|
| HTTP | `api/openapi.yaml` |
| event | one JSON Schema for each type |
| library | package `exports` and declarations |
| storage | migrations |

In a suite, the contracts live in one folder. See [suite.md](../../platform/suite.md#repository). Commit generated files, or prove in CI that they reproduce. A generated type does not replace the parse of the value.

### What Is Breaking

The [HTTP contract](../../platform/http-contract.md#versions-and-compatibility) and the [event contract](../../platform/events.md#evolution) say what is compatible. In addition:

- Breaking: a new required request field, a removed or renamed field, fewer accepted values, or a new meaning, unit, precision, order, nullability or omission rule.
- The status and the problem `code` are part of the contract.
- A new enum value breaks a consumer that rejects unknown values. Document what a consumer does with one.
- Check both directions of a rollout and a rollback: old producer with new consumer, and the reverse. Internal APIs also overlap.

### Deprecation

Do not version an additive change. For a breaking one, add a parallel field, route, event type or major version. Move the consumers, watch the remaining use, then remove the old one. Follow [the recipe](../recipes/deprecate-and-remove-contract.md). It also lists what a deprecation records.

### Shared Schemas

- Share a schema only as a versioned package with an owner. Never import source from another repository.
- A shared TypeScript type proves nothing about the wire. The consumer still parses, and ignores unknown members.

### Delivery Semantics

State whether a write is safe to retry, the scope and lifetime of its key, and which response is replayed. State the delivery, order, duplication and replay of each message.

### Libraries

Use semantic versioning. Exports, types, behavior, errors, side effects and the supported Node.js or browser range are the API. A breaking declaration needs a major version. Test the packed package in a consumer.

## Common Mistakes And Forbidden Patterns

- A shared interface while the payloads drift.
- A generated client as the only compatibility test.
- An event name with a new meaning.
- A removal without data about its use.

## Verification And Proof

- Contract tests check the producer output and the consumer parser against the artifact.
- Golden fixtures cover each supported version and an added field.
- Mixed versions work in a rollout and in a rollback.
- Telemetry counts the use of a deprecated contract, without identifiers as attributes.
- A breaking change has an ADR, a migration path, a release note and proof of removal.

Related: [serialization](serialization.md).
