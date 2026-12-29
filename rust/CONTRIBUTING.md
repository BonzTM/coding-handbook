# Contributing To This Handbook

> This document is about changing the handbook. It is not a rule for projects built from it.

## Default Approach

The handbook is a set of rules with working proof. A change is complete when the fast path, the topic document, the recipe, the template, and the reference still agree.

### Where A Change Belongs

| Change | Place |
|---|---|
| a rule that applies everywhere | [AGENTS.md](AGENTS.md), and its reason in [maintainer-reference.md](maintainer-reference.md) |
| a new kind of change | a row in Change Routing |
| detail about one topic | `foundations/`, `services/`, `quality/`, or `operations/` |
| steps | `recipes/` |
| a crate choice | [decisions/framework-selection.md](decisions/framework-selection.md) only. Other documents link to it. |
| a file to copy | `templates/`, and its row in the index |
| code | `reference/` first, then the document that describes it |

### House Style

- Topic documents: title, one-line purpose, `## Default Approach`, `## Common Mistakes And Forbidden Patterns`, `## Verification And Proof`, links.
- Recipes: Files To Touch, Steps, Invariants, Proof.
- Checklists: boxes that a reviewer can check against evidence.
- Write short, active sentences. Put one instruction in each step. Put a warning before the step it protects.
- State decisions. Do not teach the language.
- Link to working code instead of copying it. When you must show code, compile it first.
- A claim about a tool or library needs a source: its documentation, its source code, or a test you ran.

### Version-Sensitive Facts

Rust crates change often. When you update a reference, look for text that depends on the old version. These facts were checked with the versions in the manifests:

- `axum::serve` sets no hyper timer, so the header timeout does not apply.
- `tonic` reports its own timeout as `CANCELLED`.
- `jsonwebtoken` does not check `nbf`, `iss`, or `aud` presence by default.
- SQLx uses `sslmode=prefer` by default.
- Clippy's test allowances do not reach helper functions under `tests/` of a workspace member.
- `shutdown_with_timeout` of the OpenTelemetry meter provider ignores its limit.
- Without a reader, the OpenTelemetry SDK logs an error for each observable instrument.
- `CancellationToken::run_until_cancelled` can return the result of a future that ended together with the cancellation.

### Changing The References

```bash
make verify          # in the project you changed
./verify rust        # from the root: all four, plus the policy probes
```

For `exampleservice` and `exampleworker`, also run `make test-integration`. After a change of the HTTP contract, run `make openapi`.

`./verify` compares the templates with the references, and the modules that several references share. Change every copy.

### Changing An Invariant

Record the decision first. Use [templates/adr-template.md](templates/adr-template.md) and the process in [decision-records.md](../platform/process/decision-records.md). Then change every document that states the rule.

## Common Mistakes And Forbidden Patterns

- A document that describes code the reference does not contain.
- A crate version written in prose.
- A rule stated in two documents with different words.
- An example that was never compiled.
- A new tool in the gate that repeats what Cargo already does.

## Verification And Proof

- `./verify` passes at the root. It checks links, headings, routing rows, and indexes.
- `./verify rust` passes.
- The pull request follows [git-workflow.md](../platform/process/git-workflow.md).
