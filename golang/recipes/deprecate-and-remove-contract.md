# Recipe: Deprecate And Remove A Contract

Use this when an endpoint, a field, an event, a column or an exported name must go. Rules: [contracts-and-compatibility.md](../foundations/contracts-and-compatibility.md#remove-a-contract).

## Files To Touch

- the contract file
- the code that serves the old part, and a counter for its use
- `CHANGELOG.md`

## Steps

1. Ship the replacement.
2. Mark the old part:

   | Boundary | Mark |
   |---|---|
   | HTTP | `deprecated: true` in OpenAPI. The headers `Deprecation: @<unix time>` ([RFC 9745](https://www.rfc-editor.org/rfc/rfc9745)) and `Sunset: <HTTP date>` ([RFC 8594](https://www.rfc-editor.org/rfc/rfc8594)). |
   | gRPC | `[deprecated = true]` on the field, or `option deprecated = true;` in the method |
   | event | a note in the schema. Publish the old and the new type. |
   | column | stop writing it, then stop reading it |
   | Go name | `// Deprecated: use X.` |

3. Count the use of the old part, with its name as the attribute. Log the caller, so you can ask them.
4. Announce the replacement and the earliest removal date in the changelog.
5. Wait until the count is zero for a full business cycle and the date has passed.
6. Remove it:
   - HTTP: delete the route from the code and the contract. It becomes a 404.
   - gRPC: delete the field and reserve its number and name.
   - event: stop publishing the old type.
   - column: drop it in its own migration, one release after the last read.
   - Go name: remove it in the next major version.

## Invariants

- The date alone is not a reason to remove. The count decides.
- Old and new work at the same time during the whole period.

## Proof

- A test finds both headers on the old route.
- The pull request of the removal shows the count.
- `make api-breaking` reports exactly this removal. State it in the pull request.
