# Contracts And Compatibility

How to change something that other code depends on. The shared rules are in the [HTTP contract](../../platform/http-contract.md#versions-and-compatibility) and the [event contract](../../platform/events.md#evolution).

## Default Approach

| Boundary | Source of truth | Check for a breaking change |
|---|---|---|
| HTTP | `api/openapi.yaml` | `make api-breaking` runs `oasdiff` |
| gRPC | `api/<domain>/v1/*.proto` | `make api-breaking` runs `buf breaking` |
| events | `api/events/<type>.schema.json` | review, and a test of the encoder against the schema |
| database | `internal/db/migrations` | the previous version runs on the new schema |
| metrics | name, unit and attributes, see the [contract](../../platform/operations.md#metrics) | review, with the dashboards and alerts that use them |
| library | exported Go names | `gorelease` before the tag |

In a repository with several services, these files are in `contracts/`. See the [suite contract](../../platform/suite.md#repository).

### What Breaks A Client

- **Safe:** a new endpoint, a new optional input, a new member in an output, a new field number, a new exported name.
- **Breaking:** a removal, a rename, another type, a new required input, a stricter check, another meaning of an old value.
- **Dangerous:** a new value of an output enum. It breaks each client that rejects unknown values. Add it only when all clients map an unknown value to a [safe default](data-modeling.md#enums).
- **Breaking in Go only:** a new method on an exported interface, or a new field in a struct that users compare or write without names.

### Remove A Contract

1. Add the replacement.
2. Mark the old part as deprecated, with the replacement and the earliest removal date.
3. Measure its use.
4. Remove it when the use is zero and the date has passed.

[deprecate-and-remove-contract.md](../recipes/deprecate-and-remove-contract.md) has the steps for each boundary.

### Versions Of A Library

- A tag has the form `v1.2.3`. It is the only source of the version. Do not add a `VERSION` file or a constant that can differ from it. A breaking change needs a new major version.
- From version 2, the module path ends in `/v2`. Users can then import both.
- `v0` promises nothing. Move to `v1` when others depend on it.

An application has a version for its operators. Its contracts have their own versions.

## Common Mistakes And Forbidden Patterns

- An API type that mirrors a table.
- A breaking change in a minor version.
- A removal because "nobody uses it" without a measurement.
- Generated code in place of the source as the contract.

## Verification And Proof

- `make api-breaking BASE=origin/main` passes, or the pull request explains the break and its transition.
- Each contract has a test that compares real output with it.
