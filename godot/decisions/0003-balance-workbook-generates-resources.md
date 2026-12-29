# 0003. The balance workbook generates the resource files

## Status

Accepted, 2026-12-29.

## Context

The game design handbook makes the balance workbook the only source of tuning numbers. This handbook let designers edit `.tres` files in the inspector. The same number had two owners. Godot also imports every `.csv` as a translation. A game that read `res://data/objects.csv` worked in the editor, and the file was absent from the export.

## Decision

1. The workbook is the source. Its CSV export is committed in `design/balance/`.
2. A script in `tools/` converts it to typed `.tres` files in `data/`. Commit those files too.
3. The gate runs the script with `--check` and fails when a `.tres` file and the workbook differ.
4. `design/` and `tools/` contain an empty `.gdignore`, so Godot does not import or export them.

## Consequences

- Do not edit a generated `.tres` file in the inspector. Resources that hold no tuning number, such as themes and curves drawn by hand, are not affected.
- A designer needs one command to see a change in the game.

## Alternatives Considered

- **`.tres` as the source, workbook as a report.** Rejected. Curves, simulations and the change log live in the workbook.
- **Read CSV or JSON at run time.** Rejected. It loses the typed properties and needs export filters.
