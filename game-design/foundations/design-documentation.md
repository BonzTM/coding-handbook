# Design Documentation

Which design documents exist, who owns each one, and how they stay equal to the build. Documentation communicates decisions. It does not prove that work happened.

## Default Approach

Write one visual page for each system. Back it with living data: the workbook, the decision records and the playtest reports. There is no monolithic game design document. Documents record what the cycle of [prototype](../quality/prototyping.md), [playtest](../quality/playtesting.md) and revision decided. They do not decide in advance what no prototype has tested.

### One-Page Designs

Each system that more than one person builds against gets a one-page design. The model is Stone Librande's practice on Diablo III, Spore and SimCity (["One-Page Designs", GDC 2010](https://gdcvault.com/play/1012356/One-Page)). A design document exists "to efficiently communicate ideas", and "most people only read the first page anyway". So the page is the design, not the summary of a longer document.

- One page describes one system. A page that needs a second page describes two systems. Split it.
- Prefer diagrams, annotated mockups and flow arrows to paragraphs. A page of prose is a compressed monolith.
- Each discipline can act on the page: an engineer can scope it, an artist can list the assets, a tester can derive checks. If one cannot, add the missing region to the page, not an appendix.

The recipe is [write-a-one-page-gdd.md](../recipes/write-a-one-page-gdd.md).

### Living Documents

- A document is living when it has a named owner, a last-updated date and a sync trigger: the event in the build that forces an edit. A document that lacks one of them is dead on arrival.
- A decision with lasting consequences becomes a [DDR](../decisions/design-decision-records.md). The page states the current design. The DDR keeps the reason why the alternatives lost.
- Tuning values never live in prose. They live in the [balance workbook](../templates/balance-spreadsheet-spec.md) or the data files of the build. Documents link to them.
- For questions of [feel](game-feel.md), the playable build outranks each document.
- Do not go to the other extreme. A team that writes nothing down cannot onboard or hand off, and it argues the same decisions again at each milestone. The build shows what the game does. It cannot record why.
- Some publishers and platform holders require milestone documentation. Export it from the living documents. It is not the working format.

### Documents And Owners

A design fact lives in one document. The others link to it.

| Document | Owner | Rules | Update when |
|---|---|---|---|
| Identity one-pager: pillars, hook, audience | creative or design lead | [design-pillars-and-vision.md](design-pillars-and-vision.md) | a pillar changes. This is rare and needs a DDR |
| System one-pagers | the designer of that system | this page | the system changes in the build |
| Balance workbook | systems designer | [economy](../disciplines/economy-and-progression.md), [balance](../disciplines/difficulty-and-balance.md) | a tuning value changes |
| [Scenario records](../templates/scenario.md) | Designer responsible for the rule | [Scenario testing](../quality/simulation-and-scenario-testing.md) | Rule, input or data revision changes |
| Design decision records | the person who proposes the decision | [design-decision-records.md](../decisions/design-decision-records.md) | a pillar-level or cross-system decision lands |
| Playtest scripts and reports | playtest coordinator | [playtesting.md](../quality/playtesting.md) | each session |
| Telemetry and tuning notes | live or systems designer | [live-tuning-and-telemetry.md](../operations/live-tuning-and-telemetry.md) | each live tuning change |

### Keep Documents In Sync

A document that contradicts the build is worse than no document, because new team members trust it.

- A change of player-facing behavior updates the one-pager in the same change, or marks the page stale with an owner and a date. A design review that skips this check is incomplete.
- A finding that changes a design goes into the one-pager, and at pillar level also into a DDR. The report is the evidence. The page is the decision.
- Delete or stamp a stale document. Never keep it silently. A document without an owner is stale.
- Use onboarding as the audit. A new team member reads the one-pagers, plays the build and files each mismatch as a bug.

## Common Mistakes And Forbidden Patterns

- One fact in several documents. A drop rate in the one-pager, the workbook and a wiki page drift apart.
- A pillar-level decision that exists only in a chat or in the memory of a meeting.

## Verification And Proof

- Each system in the scope of the build has a one-page design with an owner and a date. Check both directions: no shipped system without a document, and no documented system that was cut.
- Pick three one-pagers and play the build against them. Fix or stamp each mismatch in the same pass.
- The number of tuning values in prose documents is zero. Search for numbers and replace them with links to the workbook.
- Compare the project's `design/decisions/` records with the milestone change list. Check each pillar change and cross-system decision against the [DDR process](../decisions/design-decision-records.md).
- The documentation items of the latest [design review](../checklists/design-review.md) pass.
