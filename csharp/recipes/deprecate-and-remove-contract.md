# Recipe: Deprecate And Remove A Contract

Use this to remove a route, a field, an RPC, an event, a public C# member or a column. It takes several releases. [contracts-and-compatibility.md](../foundations/contracts-and-compatibility.md#deprecation-policy) has the policy.

## Files To Touch

- the source of the contract: wire type, `.proto`, event schema, public member or migration
- the code that serves it, and a counter in `Telemetry/`
- `api/openapi.json`, `CHANGELOG.md`
- tests for both releases

## Steps

### Release 1: Announce

1. Ship the replacement. The old part still works in every way.
2. Mark the old part:

   | Contract | Marker |
   |---|---|
   | HTTP route | the headers `Deprecation` ([RFC 9745](https://www.rfc-editor.org/rfc/rfc9745)) and `Sunset` ([RFC 8594](https://www.rfc-editor.org/rfc/rfc8594)), from an endpoint filter, and `deprecated` in OpenAPI |
   | HTTP or event field | a note in the description. Continue to send it. |
   | proto field or RPC | `deprecated = true` |
   | C# member | `[Obsolete]` with the replacement, the version of the removal and a `DiagnosticId` |
   | column | nothing visible. Follow the [four releases](../../platform/operations.md#data). |

3. Count each use, with the name of the contract element as the only attribute. A log record with the calling client shows whom to ask.
4. Write into the changelog: what goes, what replaces it, and the first release that can remove it. Tell the known consumers.

### Between The Releases

5. Watch the counter. Move the consumers. Wait until it shows zero for the announced time. Include a period in which rare jobs run, for example the end of a month.

### Release 2: Remove

6. Remove it:

   | Contract | Removal |
   |---|---|
   | HTTP route | delete it. Return 410 only while clients still ask, otherwise 404. |
   | HTTP or event field | stop writing it, and delete it from the type and the schema |
   | proto field or RPC | delete it, and `reserve` the number and the name |
   | C# member | delete it in a major version |
   | column | drop it in its own migration, after no running version uses it |

7. Announce the removal, and delete the counter.

## Invariants To Preserve

- Zero use decides, not the date alone.
- Old and new clients, and old and new instances, work during the whole time.
- A field number or a field name never returns with another meaning.
- A dropped column comes back only from a backup.

## Proof

- Release 1: a test sees the headers and the unchanged behavior. The counter moves.
- The pull request of the removal shows the query of the counter and its zero.
- A test reads an old body with the new code.
- Release 2: the route gives 404 or 410, and CI reports the break that you intended. Accept it in the pull request.
- `pwsh ./verify.ps1` passes in every release.
