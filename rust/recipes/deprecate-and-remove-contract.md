# Recipe: Deprecate And Remove Contract

Use this when you want to retire a route, field, event, setting, or public Rust item that others may use.

## Files To Touch

- the contract and its documentation
- `crates/service/src/metrics.rs` for a usage counter
- `CHANGELOG.md`
- later, the code and its tests

## Steps

1. Find the users: access logs, metrics, code search, and people. Name the replacement.
2. Mark it as deprecated without changing its behavior:

   | Contract | Marker |
   |---|---|
   | Rust item | `#[deprecated(since = "1.4.0", note = "use `connect`; removed in 2.0")]` |
   | HTTP route | `Deprecation` and `Sunset` response headers |
   | JSON field | the API documentation |
   | Protobuf field or method | `deprecated = true` |
   | event | the schema, and the channel its consumers read |
   | setting | a warning at startup when it is set |

3. Count its use with a metric or a log line that identifies the caller.
4. Announce it in the changelog with a removal date.
5. Move your own callers now. The gate denies warnings, so a `#[deprecated]` item with a caller in the workspace fails the build.
6. Wait until use is zero and the date has passed.
7. Remove the code, the tests, and the metric. Release it as a breaking change where versions apply.

For a database column, use the steps in [add-migration.md](add-migration.md).

## Invariants

- The replacement exists before the notice.
- Behavior does not change during the notice period.
- Removal follows evidence of zero use, not only a date.
- A removed Protobuf field number and name stay reserved.

## Proof

- A test checks the deprecation headers or warning.
- The usage metric has been zero for the agreed period.
- For a crate, `cargo semver-checks` reports the removal, and the version is a new major.
- `make verify`
