# Contributing To This Handbook

How to change `csharp/`. The [root guide](../CONTRIBUTING.md) has the rules for length and style.

## Default Approach

### Put A Rule In One Place

| Content | Place |
|---|---|
| a value or format that another service sees | `platform/`. Link it. |
| a rule that holds for every change | [AGENTS.md](AGENTS.md) |
| a rule for one subject | its page in `foundations/`, `services/`, `operations/` or `quality/` |
| the steps for one change | `recipes/` |
| a reason for the whole architecture | [maintainer-reference.md](maintainer-reference.md) |
| a library choice | [framework-selection.md](decisions/framework-selection.md) |
| an exact version | `templates/`, repeated in `reference/`. `./verify` compares both. Never in prose. |
| working code | `reference/`. A page shows only the lines that explain the rule. |

### Shape Of A Page

- A page for a subject: one sentence, `Default Approach`, `Common Mistakes And Forbidden Patterns`, `Verification And Proof`.
- A recipe: `Files To Touch`, `Steps`, `Invariants To Preserve`, `Proof`.
- A checklist: boxes that need evidence, and `Verification`.
- An index may have its own shape.

### Change Together

- A new page: a row in the [routing table](AGENTS.md#change-routing), the index of its folder, and [README.md](README.md) when a reading path needs it.
- A template: the page that owns its rule, and the same file in each reference.
- A reference: the page that describes it. `new-project.ps1` copies its code into new projects.
- A repo-wide invariant or a default: an [ADR](../platform/process/decision-records.md) first.

### Code In A Page

Copy it from the reference, or compile it before you commit. Run each command that you write.

## Common Mistakes And Forbidden Patterns

- A second copy of a rule. The copies disagree after the next change.
- An explanation of the language.
- A version number in prose.
- A page that no routing row and no index names.

## Verification And Proof

1. Run `./verify csharp` from the repository root. It checks the links, the pins, the size of each routing row, and the gates of all references.
2. Run `pwsh ./verify.ps1 -Integration` in each reference that you changed.
3. For a change of a template, create a project with [new-project.ps1](templates/README.md#create-a-project) and start its container.
