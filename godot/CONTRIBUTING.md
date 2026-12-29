# Contributing To The Godot Handbook

> For changes to the handbook. A project does not need it. The [rules for every handbook](../CONTRIBUTING.md) come first.

## Default Approach

### Where A Rule Belongs

- The reference proves the rule. Change [examplegame](reference/examplegame/README.md) first, then the page. A command that the example does not run is not proven.
- The gate lives in [verify.sh](reference/examplegame/verify.sh). [ci-and-release.md](operations/ci-and-release.md) explains its stages. When you add a check, add a broken case to [probe_gate.sh](reference/probe_gate.sh).
- [pins.env](reference/examplegame/tools/pins.env) has the versions of Godot and GUT, and [requirements-dev.in](reference/examplegame/requirements-dev.in) that of gdtoolkit. Prose names a version only to say when a feature arrived.
- A change to an [invariant](AGENTS.md#invariants), a default tool or the gate needs a record in [decisions/](decisions/README.md) in the same pull request.

### Shape Of A Page

| Kind | Sections |
|---|---|
| topic | purpose, `Default Approach`, `Common Mistakes And Forbidden Patterns` when it adds something, `Verification And Proof` |
| recipe | `Files To Touch`, `Steps`, `Invariants`, `Proof` |
| checklist | groups of boxes, then `Proof`. A box states the check and links to the fix |

This is not a Godot tutorial. State the decision, and link to the official page. Lint and run each GDScript sample.

### Files That Change Together

| When you change | Also change |
|---|---|
| a rule | its page, the reference, its recipe, its test. For an [invariant](AGENTS.md#invariants), also its reason in [maintainer-reference.md](maintainer-reference.md) |
| `gitignore.txt`, `gitattributes.txt` or `gdlintrc.txt` in `templates/` | the same file in examplegame |
| a setting in the `project.godot` of examplegame | [project-settings-conventions.md](templates/project-settings-conventions.md) |
| the shape of a new project | [new_project.sh](templates/new_project.sh), [new-project.md](checklists/new-project.md) |
| a new page | the [routing table](AGENTS.md#change-routing), the index of its directory, [README.md](README.md) |

### A New Godot Release

- **Patch:** move the pin and the checksums.
- **Minor:** follow [Move The Engine Pin](operations/ci-and-release.md#move-the-engine-pin) in examplegame. Read the upgrade page, and check each page that it affects. Links to `docs.godotengine.org/en/stable/` now show the new version, so check that each quotation is still there. Compare [project-settings-conventions.md](templates/project-settings-conventions.md) with the new defaults of the Project Manager, `EditorNode::get_initial_settings()` in the engine source.
- Do not add rules for an older major version.

## Verification And Proof

```bash
./verify           # links, routes, versions, size of the routing rows
./verify godot     # the gate, its probes, and a new project
```

Each external link opens, and each quotation is on its page.
