# Contracts And Compatibility

How a published shape changes without breaking its consumers.

## Default Approach

Each contract has one source, one owner and one proof. [The HTTP contract](../../platform/http-contract.md#versions-and-compatibility), [the event contract](../../platform/events.md#evolution) and [the data rules](../../platform/operations.md#data) own the shared rules.

| Contract | Source | Owner |
|---|---|---|
| HTTP | wire models and routes, exported to `api/openapi.json` | `api/http/` |
| gRPC | `.proto` files | `api/proto/` |
| events | the payload schema, envelope, ordering key and dead-letter behavior | the producer |
| database | Alembic revisions | `db/` |
| library | exported names, exceptions, types and wheel metadata | the distribution |

If an external registry publishes the document, write down its address and which side generates the other.

A generated client comes from the published document, in a pinned and repeatable step. Never edit it.

### What Breaks A Consumer

| Change | Compatible |
|---|---|
| a new field in a response or an event | yes, because a consumer ignores unknown fields |
| a new optional request field | only if an old client keeps its behavior |
| a new required field, a removal, a rename, another type | no |
| stricter validation, another default, another meaning | no |
| a new enum value | only when every consumer has a path for an unknown value |

A server rejects unknown request fields. Deploy the server before the client that sends a new field.

### Versions

- A library uses [PEP 440](https://peps.python.org/pep-0440/) syntax with the meaning of Semantic Versioning.
- A breaking gRPC change gets a new package version.
- An internal module can change together with all its callers. A name that another repository uses is published.

### Deprecate, Then Remove

1. Ship the replacement.
2. Mark the old surface. Name the replacement and the earliest removal.
3. Tell the consumers, and write a changelog entry.
4. Measure the use.
5. Remove it in a breaking version, after the window, when the use is zero or every consumer agreed.

| Surface | Mark |
|---|---|
| Python | `DeprecationWarning` with a correct `stacklevel`. Python hides it from end users, so a test must assert it. |
| HTTP | the `Deprecation` header of [RFC 9745](https://www.rfc-editor.org/rfc/rfc9745), for example `Deprecation: @1798761600`, and the `Sunset` header of [RFC 8594](https://www.rfc-editor.org/rfc/rfc8594) |
| gRPC | the `deprecated` option |
| events | the schema |

[Deprecate and remove contract](../recipes/deprecate-and-remove-contract.md) is the procedure.

## Common Mistakes And Forbidden Patterns

- A domain object or a row that is sent as it is.
- A release that needs all consumers or all instances to upgrade at once.
- Another meaning under the same event type or field name.
- A removal because a date passed, without a measurement.

## Verification And Proof

```bash
uv run pytest tests/unit/api/http/test_contract.py tests/unit/test_openapi.py
```

- A provider test pins the shapes that it sends. A consumer test covers the fields that it uses, one added field and an unknown enum value.
- The CI `contract` job compares the document with the base branch.
- The release notes name every effect on a payload, a setting, a migration or a public name.

Related: [serialization](serialization.md), [CI and release](../operations/ci-and-release.md).
