# Templates

The documents of a project. Copy a file to its destination and fill each placeholder.

| Template | Destination in a project | Rules | Filled by |
|---|---|---|---|
| [one-page-gdd.md](one-page-gdd.md) | `design/<system>-one-pager.md`; the game identity page is `design/game-one-pager.md` | [design-documentation.md](../foundations/design-documentation.md), and [design-pillars-and-vision.md](../foundations/design-pillars-and-vision.md) for the identity page | [write-a-one-page-gdd.md](../recipes/write-a-one-page-gdd.md) |
| [playtest-script.md](playtest-script.md) | `design/playtests/<YYYY-MM-DD>-<focus>-<session>-script.md` | [playtesting.md](../quality/playtesting.md) | [run-a-playtest.md](../recipes/run-a-playtest.md), before the session |
| [playtest-report.md](playtest-report.md) | `design/playtests/<YYYY-MM-DD>-<focus>-<session>-report.md` | [playtesting.md](../quality/playtesting.md) | [run-a-playtest.md](../recipes/run-a-playtest.md), after the session |
| [balance-spreadsheet-spec.md](balance-spreadsheet-spec.md) | `design/balance/balance-spreadsheet-spec.md` and the workbook it describes | [economy-and-progression.md](../disciplines/economy-and-progression.md), [difficulty-and-balance.md](../disciplines/difficulty-and-balance.md) | [balance-an-economy.md](../recipes/balance-an-economy.md) |
| [scenario.md](scenario.md) | `design/scenarios/<slug>.md` | [simulation-and-scenario-testing.md](../quality/simulation-and-scenario-testing.md) | [run-a-balance-experiment.md](../recipes/run-a-balance-experiment.md) |
| [ddr-template.md](ddr-template.md) | `design/decisions/NNNN-<slug>.md` | [design-decision-records.md](../decisions/design-decision-records.md) | the person who proposes the decision |

- `<YYYY-MM-DD>` is the date of the session. `<focus>` is the question of the playtest in slug form. Use a non-identifying `<session>` ID to distinguish sessions on the same topic and date. Pair the script and report by their full stem.
- `NNNN` increases monotonically. Preserve gaps. Never reuse an ID.
- Each template has fields for the owner, the last-updated date and the sync trigger. Never delete them. A document without them is dead.
- A team that uses a wiki keeps the same page names and hierarchy.
- When a template and its rules differ, the page is right. The template is a bug.
- Do not rewrite filled documents when a template changes. Update each one when its sync trigger fires.
