# Contributing To This Handbook

> This page is for a change to the handbook, not for an application.

[The root guide](../CONTRIBUTING.md) owns length, style and how to shorten a page. This page adds the Python rules.

## Default Approach

A change is correct when the router, the topic pages, the recipes, the templates and the reference still agree.

### Where Things Belong

| Content | Place |
|---|---|
| invariants, routing, the proof bar | [AGENTS.md](AGENTS.md). Change it only for a new kind of change or a new rule. |
| architecture, reasons, symptoms | [maintainer-reference.md](maintainer-reference.md) |
| rules of one topic | `foundations/`, `services/`, `operations/`, `quality/` |
| the choice of a package or framework | [decisions/framework-selection.md](decisions/framework-selection.md) only |
| procedures | `recipes/` |
| evidence before a step | `checklists/` |
| files that a project copies | `templates/` |
| working code | `reference/exampleservice/` |
| a value that other languages share | [platform](../platform/AGENTS.md). Change it there first. |

### Page Shapes

- **Topic page**: title, one line of purpose, `## Default Approach` with `###` sections, `## Common Mistakes And Forbidden Patterns`, `## Verification And Proof`, related links. Keep this order.
- **Recipe**: Files To Touch, Steps, Invariants To Preserve, Proof. Commands work when you paste them.
- **Checklist**: boxes that point to evidence, then a Verification block.
- **Template**: `<placeholder>` for each value to fill. [The index](templates/README.md) names the destination. A Python source ends in `.py.txt`. Do not add a template that repeats a file of the reference.

### Keep These Together

- A new, renamed or deleted page changes [README.md](README.md), [the routing table](AGENTS.md#change-routing) and the index of its directory.
- A new invariant needs its reason in the maintainer reference and a procedure.
- A new default changes the topic page, the template and the reference.
- An invariant, a default of the stack, a package boundary or the gate changes only with an ADR. See [architecture decision records](../platform/process/decision-records.md).

### The Reference Is The Proof

Change the reference and its tests before the prose. Say it on the page when a topic has no reference code. [The README](README.md#what-is-proven) lists what is proven.

### Versions, Links And Sources

- An exact version has [one home](templates/README.md#version-homes). Prose names a version only to explain a feature. Look up each new version at its source.
- Use relative links to files and headings that exist.
- Take the behavior of Python, a package or a tool from its current official documentation. Never write an option, a rule code, a setting or a URL from memory.

## Common Mistakes And Forbidden Patterns

- A change in one file that leaves another one wrong.
- A page that no index or routing row reaches.
- "Proven" for prose that no code runs.
- A weaker rule without an ADR.
- A tutorial.

## Verification And Proof

```bash
./verify                         # links, versions, workflows, page rules
./verify python --integration    # the reference, the templates, PostgreSQL
```

After a structural change, also run the commands of [the new-project checklist](checklists/new-project.md). Follow [git workflow](../platform/process/git-workflow.md) for the pull request.
