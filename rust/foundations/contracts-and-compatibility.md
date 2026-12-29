# Contracts And Compatibility

APIs, schemas, and events are engineering surfaces with owners. This document says how to change them without breaking the people who depend on them.

## Default Approach

Every boundary has one source of truth and one owner.

| Boundary | Source of truth | Owner |
|---|---|---|
| HTTP API | wire types in `http/`; `api/openapi.json` is generated from them | the service crate |
| gRPC API | `.proto` files under `api/` | the service crate; types are generated |
| database | files in `migrations/` | the storage adapter |
| event | the schema files in `api/events/` | the producer |
| library | the public items in `lib.rs` | the crate |
| configuration | `config/` and `.env.example` | the service crate |

## What Counts As Breaking

### Wire Formats

| Change | Safe |
|---|---|
| add an optional request field | yes |
| add a response field | yes, if clients ignore unknown fields |
| add an error `code` | yes, if clients handle unknown codes |
| add an enum value to a response or an event | only when every client maps an unknown value to a safe one, as `#[serde(other)]` does |
| rename or remove a field, change its type or meaning | no |
| make an optional request field required | no |
| tighten validation | no |

A server rejects unknown fields in a request, and a client ignores them in a response. Deploy the server before a client that sends a new field. `make openapi-breaking` finds a breaking change of the HTTP API.

### Library APIs

The Cargo book's [SemVer chapter](https://doc.rust-lang.org/cargo/reference/semver.html) lists each case. These surprise people most:

- Adding a public field to a struct whose fields are all public is breaking.
- Adding a variant to an enum is breaking unless the enum is `#[non_exhaustive]`.
- Adding a required trait method is breaking. A method with a default body is usually safe.
- Tightening a generic bound is breaking.
- A type that stops being `Send` or `Sync` is breaking, and no signature shows it.
- A new major version of a dependency is breaking when one of its types appears in your public API.
- Removing a Cargo feature is breaking.

Run `cargo semver-checks` before each library release. It compares the public API with the last published version. It cannot see a change in behavior.

To keep room for change, make fields private, mark growing enums `#[non_exhaustive]`, and avoid third-party types in public signatures.

## Versioning

- Follow [SemVer](https://semver.org/). The version in `Cargo.toml` and the tag `v1.2.3` must agree. The release workflow checks this.
- Cargo treats `0.x.y` specially: a change in `x` is breaking. Move to `1.0.0` when others depend on the crate.
- Raising `rust-version` is a minor release. Say so in the changelog.
- HTTP paths carry no version by default. Evolve them by addition. For a breaking change, add the resource under `/v2/`.
- Proto packages carry a version from the first day: `widget.v1`.

## Database Changes

Old and new code run at the same time during a rollout. A migration is safe only if both work with the new schema. Spread a breaking change over [four releases](../../platform/operations.md#data): expand, switch, stop, contract. The steps are in [../recipes/add-migration.md](../recipes/add-migration.md).

## Event Contracts

- The envelope and the delivery promise are in the [event contract](../../platform/events.md). The schema of each event states its order rule.
- Publish a new event type for an incompatible change. Do not change the meaning of an old one.

See [../services/eventing-and-messaging.md](../services/eventing-and-messaging.md).

## Deprecation

Removing something published takes four steps. Do not combine them.

1. Mark it. In Rust, use `#[deprecated(since = "1.4.0", note = "use `connect`; removed in 2.0")]`. Over HTTP, send the `Deprecation` and `Sunset` headers. In a proto file, set `[deprecated = true]`.
2. Announce it in the changelog with a removal date or version.
3. Measure use. Wait until it is zero.
4. Remove it in the announced release.

The gate denies warnings, so a `#[deprecated]` item fails the build of any workspace crate that still calls it. Update those callers in the same change. The procedure is in [../recipes/deprecate-and-remove-contract.md](../recipes/deprecate-and-remove-contract.md).

## Common Mistakes And Forbidden Patterns

- A `core` type sent on the wire. Refactoring it then changes the API.
- A third-party type in a library's public signature, added without noticing.
- A migration and the code that needs it in one release, with no thought for the old replicas.
- A field whose meaning changed while its name stayed the same.
- A breaking library change released as a patch because "nobody uses it".
- Generated code edited by hand.

## Verification And Proof

- A test compares each response with its exact expected JSON.
- `cargo semver-checks` passes for a library release, or the version is a new major.
- A database test applies, reverts, and reapplies the migrations.
- The changelog names every change an operator or client must know about.

## Where To Go Next

- Wire types: [serialization.md](serialization.md)
- Releasing a library: [../recipes/release-library-version.md](../recipes/release-library-version.md)
