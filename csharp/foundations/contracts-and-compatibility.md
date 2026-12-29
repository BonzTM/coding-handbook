# Contracts and Compatibility

Who owns a contract, which change breaks it, and how to remove one. The [HTTP](../../platform/http-contract.md#versions-and-compatibility) and [event](../../platform/events.md) contracts set the rules for those formats.

## Default Approach

Each boundary has one source and one owner. A generated file or a table is never the source of a wire contract.

| Boundary | Source | Owner |
|---|---|---|
| HTTP | `api/openapi.json`, written from the wire types | `<App>.Api/Contracts/` |
| gRPC | the `.proto` files in `api/` | the gRPC host. Never edit a stub. |
| event | the schema in `contracts/events/` | the publisher |
| database | the migrations | `<App>.Infrastructure/Data/` |
| library | the public API, compared with the last release | the library project |

- An additive change is the default: a new optional field, a new endpoint, a new type.
- A new enum value breaks each reader that rejects unknown names, and the [parser of this handbook](serialization.md#enums-as-strings-on-the-wire) does. Follow the [rule for new values](../../platform/http-contract.md#versions-and-compatibility).
- A rename, a new required field, a new meaning or a stricter validation breaks a caller. When you doubt, it breaks.
- During a rollout, the old and the new version run together. Every schema and event change must work with both.
- Ordering, retries and dead letters are part of an event contract. Write them into the schema or the runbook.
- An internal type is not a contract. Change it with its callers in one pull request.

### Binary Versus Source Compatibility

An application can load your new assembly together with a library that was compiled against the old one. "It still compiles" is therefore not enough.

| Change to a public API | Binary | Source |
|---|---|---|
| new type, method or overload | compatible | usually; an overload can be ambiguous |
| new optional parameter | **breaks**, because the old signature is gone | compatible |
| field becomes a property | **breaks** | compatible |
| renamed parameter | compatible | **breaks** named arguments |
| new value of a `const` | the caller keeps the old value until it is compiled again | compatible |
| new interface member | **breaks**, without a default implementation | **breaks** |
| removed or renamed member, other return type, class to struct, unsealed to sealed | **breaks** | **breaks** |

- Add an overload in place of an optional parameter.
- Use `static readonly` in place of `const` for a value that can change.
- Set `EnablePackageValidation` and `PackageValidationBaselineVersion`. `dotnet pack` then fails on a break with the last release ([overview](https://learn.microsoft.com/dotnet/fundamentals/apicompat/package-validation/overview)). Review each suppression file.

### Versions

| Part | Raise it for |
|---|---|
| MAJOR | a binary or a source break, a removed or renamed field, another meaning, stricter validation |
| MINOR | an addition |
| PATCH | a repair without a contract change |

- `0.x.y` and a suffix such as `-preview.1` promise nothing. Publish `1.0.0` when you are ready to keep it stable.
- The tag `v1.2.3` is the version ([ADR](../decisions/0002-release-tag-is-the-version.md)).
- One application loads one version of a package. A new major version therefore moves every consumer at once, also the indirect ones. That is one more reason for additive changes.
- Two major versions side by side need a second package ID and an ADR.

### Deprecation Policy

Remove a published contract only in this order. [deprecate-and-remove-contract.md](../recipes/deprecate-and-remove-contract.md) has the steps.

1. Ship the replacement.
2. Mark the old part, and name the replacement and the release of the removal.
3. Announce it in the changelog.
4. Measure the usage. Wait for the announced release **and** for zero usage.
5. Remove it.

| Contract | Marker |
|---|---|
| C# | `[Obsolete("Use CreateOrderAsync. Removed in 3.0.", DiagnosticId = "ORD0001")]`. The ID lets a consumer silence this one warning. |
| HTTP | the `Deprecation` and `Sunset` headers, and `deprecated` in OpenAPI |
| gRPC | `deprecated = true`. The stub then has `[Obsolete]`. |
| event | a note in the schema, and a message to its consumers |

`error: true` on `[Obsolete]` is itself a source break. Use it only in the major version that removes the member.

## Common Mistakes And Forbidden Patterns

- A wire type that mirrors a table.
- A migration that expects every process to change at the same moment.
- An optional parameter in a minor version of a library.
- `[Obsolete]` without a replacement or a target.
- A removal because enough time has passed, without a measurement.

## Verification And Proof

- CI compares `api/openapi.json` and the `.proto` files with the base branch.
- A golden test fails on every change of a wire type or an event schema.
- A test reads a body of the old version with the new code.
- `dotnet pack` passes the package validation, or the version is a new major one.
- A removal links the release that announced it and the measurement that shows zero.
- Run `pwsh ./verify.ps1`. The use of an obsolete member inside the repository is an error there.
