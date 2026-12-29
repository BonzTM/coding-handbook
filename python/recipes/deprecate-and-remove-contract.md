# Recipe: Deprecate And Remove A Contract

Use this to retire an HTTP, gRPC, event, database or public Python contract over several releases. [Contracts and compatibility](../foundations/contracts-and-compatibility.md#deprecate-then-remove) has the rules.

## Files To Touch

- the contract source and its adapter
- a counter for the use of the old surface
- the changelog and the compatibility tests
- a migration, but only in the last release

## Steps

1. Ship the replacement first or together with the deprecation. The old behavior stays.
2. Mark the old surface.
   - HTTP: send `Deprecation` ([RFC 9745](https://www.rfc-editor.org/rfc/rfc9745)) and `Sunset` ([RFC 8594](https://www.rfc-editor.org/rfc/rfc8594)), and set `deprecated=True` on the operation.
   - gRPC: set the `deprecated` option.
   - Python: raise a `DeprecationWarning` that names the replacement.
   - Database: follow [the four releases](../../platform/operations.md#data).
3. Count the use where the old surface is served. Use attributes with fixed values, never a caller identity or a secret.
4. Announce the replacement, the window and the earliest removal.
5. Remove it when the counter was zero for the whole window, and every supported consumer has moved.
6. Reserve removed protobuf names and numbers. Release a breaking version, and name the removal in the changelog.

## Invariants To Preserve

- A date alone never permits a removal.
- Old and new clients, and mixed versions of the service, work during the window.
- The removal has a rollback. Applied revisions and used field numbers never change.

## Proof

```bash
uv run pytest tests/unit/api/http
make test-integration
make verify
```

Test both headers, the warning, and later the 404 or 410. Put the query that shows zero use into the pull request of the removal.
