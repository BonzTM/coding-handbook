# Contributing To The Go Handbook

> For changes to the handbook. A project does not need it.

## Default Approach

### Where A Rule Belongs

- **A rule has one home.** Other pages link to it. A value that other languages share belongs to [platform/](../platform/README.md).
- The reference proves the rule. Change the code first, then the page.
- An exact version is in `go.mod`, `tools/go.mod`, a Dockerfile, a workflow or the compose file. Prose names a version only to say when a feature arrived.

### Shape Of A Page

| Kind | Sections |
|---|---|
| topic | purpose, `Default Approach`, `Common Mistakes And Forbidden Patterns`, `Verification And Proof` |
| recipe | `Files To Touch`, `Steps`, `Invariants`, `Proof` |
| checklist | groups of boxes, then `Verification` |
| record | the [ADR template](templates/adr-template.md) |

Write short active sentences. Put one instruction in a sentence. Put a warning before the step. Give the reason when a reader would doubt the rule. Compile each code sample.

### Files That Change Together

| When you change | Also change |
|---|---|
| a rule | its page, its reference, its recipe, its test |
| a file in `templates/` | the copy in each reference |
| `internal/runtime`, `internal/telemetry`, `internal/testutil`, `internal/auth`, `internal/db/driver_error.go` | the same package in the other references |
| a new page | the routing table in [AGENTS.md](AGENTS.md#change-routing), the index of its directory, the map in [README.md](README.md) |
| the shape of a new project | [new-project.go](templates/new-project.go) and [new-project.md](checklists/new-project.md) |

### An ADR For An Invariant

A change to an invariant in [AGENTS.md](AGENTS.md#invariants), a default library or the gate needs a record in [decisions/](decisions/README.md) in the same pull request.

## Common Mistakes And Forbidden Patterns

- A check that is weaker so that something passes.
- A check without a proof that it fails.
- A copy of a value from the platform contract.
- A page that explains the language.

## Verification And Proof

```bash
./verify                                                  # links, routes, versions
./verify golang                                           # all references and the templates
TEST_DATABASE_URL=... ./verify golang --integration       # SQL
```

When you change a template or the generator, also create a project of each shape in an empty directory. Run its gate, and start the compose stack of the three service shapes.

The branch and commit rules are in [git-workflow.md](../platform/process/git-workflow.md).
