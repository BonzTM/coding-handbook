# Project Setup

Layout, names, addons, baseline settings and version control of a Godot repository. A new project comes from [new-project.md](../checklists/new-project.md), which copies [examplegame](../reference/examplegame/README.md).

## Default Approach

### Layout

Group by feature. A scene, its script and its art share one directory, as the [official guide](https://docs.godotengine.org/en/stable/tutorials/best_practices/project_organization.html) says. Never split by file type into `scenes/`, `scripts/` and `assets/`.

```text
project.godot  export_presets.cfg  verify.sh  LICENSE  .gitignore  .gitattributes
addons/        third-party code and assets only
autoload/      scripts that are registered as autoloads
characters/    one directory per feature: player/player.tscn, player.gd, player.png
levels/
ui/            screens; ui/theme/ holds the one project theme
data/          Resource scripts and generated .tres files
persistence/   save and settings schemas
localization/  translation sources
test/          unit/, integration/, full_disk/
tools/         gate and generators
design/        design documents, balance/*.csv
decisions/     ADRs
docs/
```

- The guide prescribes feature directories and `addons/`. The other names are a convention of this handbook.
- `tools/`, `design/`, `decisions/` and `docs/` each hold an empty `.gdignore`. Without it, Godot imports a balance CSV as a translation and ships design images in the game.
- Put an asset into a shared directory only when several features really use it.

### Names

- Files and directories are `snake_case`. C# scripts are the only exception: they are PascalCase, like their class.
- The reason is not style. The exported PCK is case-sensitive, and Windows and macOS usually are not. A path with the wrong case works in the editor and fails in the exported game.
- Node names are PascalCase, like the built-in nodes.
- [gdscript-style-and-typing.md](gdscript-style-and-typing.md) owns the names inside scripts.

### Addons

- All third-party content is in `addons/`, and no first-party code is.
- An addon is a dependency. Before you add one, check that no engine feature does the job, that it is maintained, and that it supports the pinned Godot version. Record the reason in an [ADR](../decisions/README.md).
- Commit it. Record its source and version, so that an upgrade is a diff against a known base.
- Never edit it in place, because an upgrade removes the change. To change it, fork it upstream. If a local patch is unavoidable, record it in an ADR, so that the next upgrade applies or drops it on purpose.

### Baseline Settings

[project-settings-conventions.md](../templates/project-settings-conventions.md) lists the settings and their reasons. Review a change to `project.godot` like code. These matter from the first day:

- the name and the main scene. Without a main scene, the project does not run in CI
- `untyped_declaration` as an error
- `physics/3d/physics_engine` by name, because a `project.godot` that the Project Manager did not create gets the older engine
- input actions in the InputMap

`tools/pins.env` is the only home of the Godot and GUT versions. See [Move The Engine Pin](../operations/ci-and-release.md#move-the-engine-pin).

### Version Control

Copy [.gitignore](../templates/gitignore.txt) and [.gitattributes](../templates/gitattributes.txt). They follow the [official guide](https://docs.godotengine.org/en/stable/tutorials/best_practices/version_control_systems.html).

- Never commit `.godot/`, the regenerable cache, or `*.translation`, the output of a translation import. Commit the CSV or PO source.
- Commit each `.uid` file next to its script or shader, and each `.import` file next to its asset. Move and delete them together with their source. Godot creates a missing `.uid` on import. After you write a script outside the editor, run `godot --headless --import` and [commit the `.uid` file](https://godotengine.org/article/uid-changes-coming-to-godot-4-4/).
- Save scenes and resources as text, `.tscn` and `.tres`. Binary `.scn` and `.res` files cannot be reviewed or merged.
- Save them with the pinned editor version. Another version can rewrite unrelated lines.
- Set up Git LFS before the first commit of an image, model, sound or font. Added later, the binaries stay in the history. Each CI checkout needs `lfs: true`.
- On Windows, set `core.autocrlf` to `input`. Otherwise text scenes show line-ending changes.

## Common Mistakes And Forbidden Patterns

- A shared directory that collects everything. It is the split by file type under a new name.
- A script or asset that moved without its `.uid` or `.import` file.
- A `LICENSE` that is missing, or that was copied without a decision about how the project ships.

## Verification And Proof

```bash
git check-ignore .godot                              # prints .godot
git lfs track                                        # lists every binary type in the repository
git ls-files | grep -E '\.(scn|res|translation)$'    # prints nothing
git ls-files | grep -vE '\.cs$|^addons/' | grep '[A-Z]'   # only names that a tool requires, such as README.md
```
