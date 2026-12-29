# Recipe: Write A One-Page GDD

Use this when a game concept, system, feature or mode needs a spec that the team will read. [design-documentation.md](../foundations/design-documentation.md) owns the rules.

## Files To Touch

- a copy of the [one-page template](../templates/one-page-gdd.md), named for the system, with the other design documents of the project
- the [pillars](../foundations/design-pillars-and-vision.md) of the project: read, not edited
- a [DDR](../templates/ddr-template.md), only if the page overturns a recorded decision

## Steps

1. Limit the page to one system or one concept. If the material needs two pages, write two one-pagers. Never shrink the font or spill over.
2. Fill the header first: system name, owner, date, sync trigger and the design pillar this system serves. If you cannot name a pillar, the game may not need the system. Go back to [concept intake](../checklists/concept-intake.md).
3. At intake, state the loop hypothesis in one sentence. Once design begins, build the central visual first: a loop diagram, a state machine, a level flow, an economy graph or an annotated mock. Its labels are the spec. Prose adds only what the visual cannot carry.
4. Link each tunable to its [workbook key](../templates/balance-spreadsheet-spec.md). Mark provisional estimates in the workbook. Keep values there so a tuning pass cannot leave stale numbers on the page.
5. Put decisions and open questions in separate blocks, so that a reader sees at once what is settled. Delete each unused section of the template.
6. Test the page. Give it to a fresh reader who has not seen the system, and let them explain the system back without your help. Fix the page, not the reader. Test it again with another fresh reader.
7. When a prototype or playtest changes the system, change the page in the same pass.

## Invariants To Preserve

- One page describes one system. The visual carries the spec.
- No template placeholder survives to review.

## Proof

- a fresh reader explains the system back accurately, without help
- a concept page passes [concept intake](../checklists/concept-intake.md). Before build commitment, the developed design passes [design review](../checklists/design-review.md).
- the reviewer can follow every tuning reference to a current workbook row
- if the page overturned a recorded decision, the DDR landed in the same change
