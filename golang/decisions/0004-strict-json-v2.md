# 0004. Use encoding/json/v2 At The Boundaries

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

`encoding/json` accepts `{"role":"reader","ROLE":"writer"}` and keeps one of the two values without an error. A gateway in front of the service can keep the other one. `encoding/json/v2` is part of the standard library since Go 1.27. It rejects duplicate names, compares names exactly and encodes a nil slice as `[]`.

## Decision

We use `encoding/json/v2` for every body that the service reads or writes. A server also sets `json.RejectUnknownMembers(true)` for its own requests. A consumer and a client do not.

## Consequences

- **Good:** An ambiguous body gets a 400.
- **Good:** An empty list is `[]`, as the platform contract requires.
- **Bad:** Code that depends on the old behavior, such as names in another case, must change.
- **Review when:** never, unless the package leaves the standard library.

## Alternatives

- **`encoding/json` with `DisallowUnknownFields`:** it still accepts duplicates and other spellings of a name.
