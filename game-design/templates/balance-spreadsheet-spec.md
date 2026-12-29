<!--
Copy to design/balance/balance-spreadsheet-spec.md in the project. The workbook lives where the team keeps shared sheets.
With this spec, a reviewer can audit the numbers without asking the owner.
Update it in the same change that adds, removes or renames a tab, column, curve formula or export key.
This file specifies the artifact, not the method. The method is in
[difficulty-and-balance.md](<HANDBOOK_URL>/disciplines/difficulty-and-balance.md) and
[economy-and-progression.md](<HANDBOOK_URL>/disciplines/economy-and-progression.md).
Replace each <PLACEHOLDER>. Delete a tab that does not apply, and say why.
-->

# Balance Spreadsheet Spec: <PROJECT_NAME>

The committed numeric model of <PROJECT_NAME>: each cost, reward, drop rate, timer and difficulty scalar, with the derivation that justifies it.

## Purpose And Scope

- **Workbook location:** <URL OR REPO PATH>. Access: <WHO CAN EDIT / WHO CAN VIEW>.
- **Owner:** <PERSON OR ROLE>. Changes land by <EDIT DIRECTLY | REVIEWED COPY | PR ON EXPORTED FILES>.
- **Last updated** `<DATE>` · **Sync trigger** <MODEL, SCHEMA OR EXPORT CHANGE>
- **Single source:** the workbook holds every tunable number. A value in the build without a row in the workbook is drift.
- **In scope:** object costs and benefits, faucet and sink rates, XP and progression thresholds, drop tables, timers, difficulty scalars, floor and ceiling of dynamic difficulty (DDA). If a designer would ever retune it, it has a row here.
- **Out of scope:** logic, content and narrative.
- **Export path:** workbook tab -> `design/balance/<TAB>.csv` -> <GENERATOR SCRIPT> -> engine data files or <REMOTE-CONFIG NAMESPACE>. Commit the CSV and the generated files. CI runs the generator in check mode and fails on a difference. Never edit an exported or generated file by hand. Fix the workbook and export again. For Godot, export one CSV for each Resource class, with `id` and exactly its exported properties. Leave out the cost, curve and note columns, because the generator refuses other columns. See [numbers from the balance workbook](<HANDBOOK_URL>/../godot/foundations/resources-and-data.md#numbers-from-the-balance-workbook).

## Tab Layout

One tab for each concern. No number lives outside these tabs. No merged cells, no color as data, no blank spacer rows: each tab must survive a machine export.

| Tab | Holds | Feeds |
|---|---|---|
| `Objects` | one row for each object that needs balance, with all cost and benefit terms | `Curves`, `Export` |
| `Resources` | one row for each resource or currency: faucets, sinks, intended net flow per session, terminal player value | `Simulation`, `Export` |
| `Curves` | the parameters of the fitted cost curves, one named fit per resource domain; exchange-rate assumptions | the deviation columns of `Objects` |
| `DifficultyCurve` | one row per level/chapter: skill tested, target fail rate, target completion time, target quit rate, planned rest valleys, predicted and measured values | [difficulty tuning](<HANDBOOK_URL>/recipes/tune-a-difficulty-curve.md) |
| `Simulation` | behavior profiles, session counts, pool histories, drift and target bands | [economy sign-off](<HANDBOOK_URL>/recipes/balance-an-economy.md) |
| `Export` | everything that ships: a flattened `key -> value` view, or for Godot one table for each Resource class | build data / remote config |
| `ChangeLog` | append-only history of every value change | review and rollback |

- Add a project tab (`DropTables`, `Matchups`, <OTHERS>) only with a row in this table and with its columns specified below, in the same change.
- `Matchups`, for a game with counter relationships, has one row per pair of options with the intended win rate at equal skill.

## Cost And Benefit Columns

In `Objects`, each cost and benefit is its own column with a unit, never prose. Hidden terms are the usual source of "mystery" imbalance.

| Column | Type | Rule |
|---|---|---|
| `id` | string | stable, matches the data id of the build; never reused |
| `name` | string | display name, informational only |
| `domain` | enum | the resource domain whose curve prices this object (one curve per domain) |
| `cost_<term>` (one column per term) | number + unit | each term that the player gives up: resource price, drawback magnitude, setup requirement, opportunity cost |
| `benefit_<term>` (one column per term) | number + unit | each term that the player gains |
| `cost_total` | formula | weighted sum of `cost_*`. The weights live in `Curves`, never inline |
| `benefit_total` | formula | weighted sum of `benefit_*` |
| `curve_benefit` | formula | benefit that the curve of the domain predicts at `cost_total` |
| `deviation` | formula | `benefit_total - curve_benefit`; computed, never typed |
| `deviation_note` | text | required when `abs(deviation) > <THRESHOLD>`: why the object is off the curve on purpose, with a DDR link if it moves an invariant |
| `derivation` | text/link | where the raw terms came from: playtest, simulation run, comparable object, or DDR |

- A new cost or benefit term needs a new column and a weight row in `Curves`. Update the row of every existing object in the same change.
- `Resources` has these columns: `resource`, `faucets` (each with rate per session), `sinks` (each with rate per session), `net_flow_target` (a band, not a point), `terminal_value` (the player desire that it serves). A faucet without a sink fails review.

## Curve Formulas

- Store one fitted curve per resource domain as named parameters in `Curves`, for example `curve_<domain>_a` and `curve_<domain>_b` for `benefit = a * cost^b`. Formulas then use names, not cell coordinates. Current fits: <LIST DOMAIN -> FORMULA + PARAMETERS + DATE FITTED>.
- Late-game fit check per domain — <SHARED OR SEPARATE FIT, EVIDENCE AND BREAKPOINT IF USED>. See [cost curves](<HANDBOOK_URL>/disciplines/difficulty-and-balance.md#cost-curves).
- A comparison between currencies needs an exchange-rate row in `Curves`: `<CURRENCY_A> = <RATE> * <CURRENCY_B>`, with the DDR that set it. No formula converts currencies with an inline constant.
- A new fit reprices every object in the domain. It is a design decision. Write a DDR, and log the old and new parameters in `ChangeLog`.
- A reviewer can recompute the `deviation` of any object from its row and `Curves` alone. If a hidden constant is needed, the spec is broken.

## Simulation

- **Model:** <SPREADSHEET FLOW TAB | MACHINATIONS MODEL AT URL + VERSION>. For an external model, pin its version next to the workbook and copy its inputs into `Simulation`, so that a reviewer does not need the tool.
- **Profiles** — median at intended pace, no-spend floor and maximum-efficiency optimizer. For each, specify <SESSION LENGTH, FREQUENCY, ACTIVITY MIX, SPENDING RULE, FEASIBLE LIMITS>. Record profile changes in `ChangeLog` with the DDR.
- **Run:** each faucet or sink change runs the simulation again for <N> sessions per profile before merge. Record for each profile and resource the net drift, and whether it is inside `net_flow_target`.
- **Outputs live in the workbook.** Record <RUN DATE, INPUT REVISION, STARTING POOLS, DRIFT AND POOL HISTORY PER PROFILE, EXPECTED BANDS, PASS OR FAIL>. Link the scenario record when comparing revisions. Retain the prior run for comparison.
- **DDA bounds:** if the project ships any dynamic difficulty, its floor and ceiling are rows here (`dda_<param>_floor`, `dda_<param>_ceiling`).

## Change Log

`ChangeLog` is append-only. Each value change is a new row, also a revert or a correction. Never edit or delete a row.

| Column | Rule |
|---|---|
| `date` | ISO date of the change |
| `author` | who changed it |
| `keys` | export keys or object ids touched |
| `old -> new` | exact values, both sides |
| `predicted_drift` | simulation result for a change that touches the economy; otherwise `n/a` with a reason |
| `rationale` | the evidence: playtest finding, telemetry query, curve deviation, or DDR link. "Felt right" fails review |
| `rollout` | <TEST SEGMENT AND GLOBAL ROLLOUT FOR LIVE VALUES, OR OFFLINE BUILD ID> |

- A change that moves an invariant (net-flow target band, curve parameters, exchange rate, DDA bounds, profile definitions) also needs a DDR. The row links it.
- The workbook, the exported config and this spec change together.
- Each `derivation` lets a new owner rebuild the number without asking anyone.
