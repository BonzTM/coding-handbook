# Design Pillars And Vision

Experience goals say what the player should feel. Pillars are the filters that each later change must pass. Write both before the first prototype starts. No concept passes [concept intake](../checklists/concept-intake.md) without them.

## Default Approach

Set the goals first. Then prototype, playtest and revise against them. This is the playcentric process ([Fullerton, *Game Design Workshop*, 5th ed.](https://www.routledge.com/Game-Design-Workshop-A-Playcentric-Approach-to-Creating-Innovative-Games/Fullerton/p/book/9781032607009)).

### Experience Goals

- Write what the player feels, decides or masters. Never write what the game contains. "The player feels outnumbered but clever" is a goal. "Stealth mechanics and 12 enemy types" is an inventory.
- Write two to four goals. More than four means that the team has not decided what the game is.
- Phrase each goal so that a [playtest](../quality/playtesting.md) with fresh players can refute it. A goal that cannot fail is decoration.
- Name the intended aesthetics with the [MDA terms](mechanics-and-systems.md#mda-vocabulary), not with adjectives of the project. Designers build from the mechanics up, but players experience the aesthetics first ([Hunicke, LeBlanc & Zubek, "MDA", 2004](https://users.cs.northwestern.edu/~hunicke/MDA.pdf)). Goals written first start from the side of the player.
- For each goal, sketch the behavior at run time that should produce it, and the mechanics behind that behavior. This is the hypothesis. The playtest is the experiment.
- Build on a [motivation](player-psychology.md) that the target audience demonstrably has, not one that the team hopes for.

### Pillars As Decision Filters

- Derive three to five pillars from the goals. Each is a short imperative phrase plus one sentence of meaning: "Every death is the player's fault: no unavoidable damage, no off-screen kills."
- A pillar must reject things. A pillar that never caused a cut, a simplification or a redesign is a slogan. Never use a genre label, a marketing tagline or a quality adjective ("great combat", "immersive world", "fun", "polished"). They reject nothing.
- Each feature proposal, scope change and tuning direction names the pillar that it serves. If it serves none, cut it or revise the pillar set. Never make a silent exception.
- Put the goals and pillars on the [one-page overview](../templates/one-page-gdd.md), where the team sees them daily.

### Control Drift

- Pillars are stable and versioned in the design repository. To change, add or retire a pillar, write a [DDR](../decisions/design-decision-records.md). Never edit one in passing.
- Each design review asks which pillar the change serves.
- Playtest reports score findings against the goals, not against feature completeness. If a goal fails repeatedly, do not blame the testers. Change the design, or change the goal on the record.
- Log each proposal that a pillar rejects. The log shows that the pillars work. A new owner reads it first.
- Scope pressure is the main cause of drift. When production forces cuts, cut the features that are furthest from the pillars first. See [scoping-and-production.md](../operations/scoping-and-production.md#scope-cuts-and-the-cut-list).

## Common Mistakes And Forbidden Patterns

- Mechanics first, and pillars written afterwards to approve them.
- More than five pillars, or a set in which every proposal serves at least one. A filter that passes everything filters nothing.

## Verification And Proof

- The repository history shows that the goals and pillars predate the first prototype.
- Each goal is a player experience with at least one playtest question that could refute it.
- Each pillar has a logged rejection or redesign. A pillar with none after a milestone is flagged for revision.
- Recent concept intakes and design reviews answered the pillar question. They did not skip it.
- Each pillar change since the start has a DDR.
- The latest playtest report scores its findings against the goals by name.
