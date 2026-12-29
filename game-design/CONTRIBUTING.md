# Contributing To The Game Design Handbook

> For changes to the handbook. A game project does not need it. The [root guide](../CONTRIBUTING.md) has the rules for length and style.

## Default Approach

### Where A Rule Belongs

- **A rule has one home.** Other pages link to it. Each term in the [glossary](glossary.md) names its home. When you move or rename a rule, change the glossary in the same pull request.
- A process that all handbooks share belongs to [platform/process/](../platform/README.md). Keep only what is specific to games here.
- [frameworks-and-models.md](decisions/frameworks-and-models.md) owns the choice of each framework. A topic page applies it and cites its source.
- State the decision. Do not summarize a book.
- Cite a source for each claim that is not obvious: author, title and link. Quote it exactly, and only for what it says.
- Rules for one engine belong to the handbook of that engine.

### Shape Of A Page

| Kind | Sections |
|---|---|
| topic | purpose, `Default Approach`, `Common Mistakes And Forbidden Patterns`, `Verification And Proof` |
| recipe | `Files To Touch`, `Steps`, `Invariants To Preserve`, `Proof` |
| checklist | groups of boxes, then `Proof` with the artifacts that show the result |
| template | fields with a `<PLACEHOLDER>`, and an owner, a date and a sync trigger |

A checklist asks whether a rule was followed. It does not state a new rule. Change the owning page first.

### Pages That Change Together

| When you change | Also change |
|---|---|
| a rule | its page, its recipe, its checklist, its template |
| an invariant in [AGENTS.md](AGENTS.md#invariants) | its topic page and its recipe |
| a file in `templates/` | the page with its rules, the recipe that fills it, the [index](templates/README.md) |
| a new page | the [routing table](AGENTS.md#change-routing), the index of its folder, the map in [README.md](README.md), the list in [maintainer-reference.md](maintainer-reference.md) |

### Change An Invariant

A change to an invariant in [AGENTS.md](AGENTS.md#invariants) or to a default framework needs an accepted [DDR](decisions/design-decision-records.md) with alternatives and consequences. Nothing else weakens an invariant: no edit in passing, no review comment, and no project that quietly deviated. The DDR is a file in `decisions/`. Every page that cites the old default changes in the same change, so that no two pages disagree. A project that needs an exception writes its own DDR, and the handbook stays as it is.

## Common Mistakes And Forbidden Patterns

- A template that contradicts its page. Treat it as a broken build.
- A source that is cited for something it does not say.

## Verification And Proof

- `./verify` prints no finding for `game-design/`. It checks links, the routing table and the indexes.
- `AGENTS.md`, the topic page, the recipe and the template of the changed rule say the same.
- Each changed invariant names its DDR in the pull request.

The branch, commit and review rules are in [git-workflow.md](../platform/process/git-workflow.md).
