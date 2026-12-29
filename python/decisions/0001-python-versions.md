# 0001. Run services on the newest Python, support three minors in libraries

- **Status:** Accepted
- **Date:** 2026-12-29

## Context

The handbook promised Python 3.11 for every shape and developed on 3.14.6. Python 3.11 gets only security fixes and [ends in October 2027](https://devguide.python.org/versions/). A service runs on one interpreter, so a lower floor is a promise that nobody tests. The pin was five releases behind, and those releases fixed security defects.

## Decision

- A service, worker or CLI requires the newest stable minor and pins its newest patch. `.python-version` and the `Dockerfile` of [the reference](../reference/exampleservice/) hold the exact version.
- A library requires `>=3.13` and tests every supported minor from there.

Move the library floor when a minor is three years old, as [SPEC 0](https://scientific-python.org/specs/spec-0000/) recommends.

## Consequences

### Good

- Code can use `uuid.uuid7()` (3.14), type parameter syntax, `typing.override` and `asyncio.Queue.shutdown()` (3.13).
- Python 3.13 [fixed a hang](https://docs.python.org/3/whatsnew/3.13.html#asyncio) when nested task groups fail together.

### Bad

- A dependency without wheels for the newest minor blocks the move. Check the compiled packages first. On 2026-12-29 every runtime package of the reference had 3.15 wheels for Linux, macOS and Windows. `grimp`, a development tool, had none for musl.

## Alternatives Considered

- **One floor of 3.13 for all shapes.** Rejected. A service gains nothing from the older syntax.
- **Stay one minor behind.** Rejected by [the platform rule](../../platform/decisions/0002-current-stable-versions.md).
