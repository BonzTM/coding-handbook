# Design Review Checklist

For each design change to mechanics, systems, content, tuning values or player-facing flow.

## Intent And Pillars

- [ ] Does the change serve at least one named [pillar](../foundations/design-pillars-and-vision.md) and contradict none?
- [ ] Is the intended player experience one sentence, and can the reviewer restate it from the change alone?
- [ ] Was the change read in both directions of [MDA](../foundations/mechanics-and-systems.md#mda-vocabulary), from the mechanics up and from the experience down?
- [ ] If the change weakens or reinterprets a pillar, does a [DDR](../decisions/design-decision-records.md) supersede the old one?

## Loop Integrity

- [ ] Is the [core loop](../foundations/core-loops.md) diagram still correct?
- [ ] Does each new action close its cycle (action, feedback, reward, next action), with no mechanic that leads nowhere?
- [ ] Does the change add a pattern to learn, or deepen a known one?
- [ ] Does each new or changed mechanic declare its [interaction surface](../foundations/mechanics-and-systems.md#interactions-between-systems)?
- [ ] If the change is arc content, is its cost accepted?
- [ ] Do the rewards of each changed mechanic agree with what the [story](../disciplines/narrative-integration.md#mechanics-and-story-agree) claims to value?

## Balance And Economy

- [ ] Is each new or changed object plotted against the [cost curve](../disciplines/difficulty-and-balance.md#cost-curves), with no strictly dominant option?
- [ ] Are the options that were viable still viable, with counterplay intact?
- [ ] Does each new faucet have a [sink](../disciplines/economy-and-progression.md), and was the model run again?
- [ ] Does each step of a value chain create a decision, not just a click?
- [ ] Is each changed tuning value in the [balance workbook](../templates/balance-spreadsheet-spec.md) in the same change, not only in the build?
- [ ] Does the [difficulty curve](../disciplines/difficulty-and-balance.md#difficulty-curve) still stay in the flow channel, with no new spike or dead zone?

## UX And Accessibility

- [ ] Can a player perceive, understand and act on the change through [signs and feedback](../disciplines/ux-and-onboarding.md#signs-and-feedback) in the game?
- [ ] If there is something to learn, is it taught by doing and placed in the existing onboarding beats, not explained in text?
- [ ] Do added effects keep the game state [readable](../foundations/game-feel.md#readability-over-spectacle)?
- [ ] Does the change keep the [accessibility minimum](../disciplines/accessibility.md#minimum-bar): remapping, text size, colorblind-safe signals and subtitles?
- [ ] For a new mechanic, does the design note state which senses and inputs it demands, its second channel and what the player can modify?
- [ ] Has each new channel between players passed the [four axes](../disciplines/multiplayer-and-social.md#disruptive-behavior)?

## Documentation Sync

- [ ] Is the [one-page design](../foundations/design-documentation.md) of each affected system updated in the same change?
- [ ] Does the project glossary give each new term one meaning and one owner, consistent with the [handbook glossary](../glossary.md)?
- [ ] Are [open decisions](../decisions/design-decision-records.md) that block build commitment resolved?
- [ ] If the change overturns a recorded decision, is that record superseded, not silently contradicted?
- [ ] Where telemetry is used, do the [event definitions](../operations/live-tuning-and-telemetry.md) still answer the design questions?

## Proof

- [ ] The stated experience goal was checked in a prototype or [playtest](../quality/playtesting.md), not argued from intuition.
- [ ] Balance claims rest on the updated cost curve or a simulation run, not on adjectives.
- [ ] For a [scenario comparison](../quality/simulation-and-scenario-testing.md), the record shows both revisions, a repeatable baseline, the target case and a neighboring case.
- [ ] For onboarding changes, the report shows fresh testers completing the changed flow unaided.
- [ ] Each open question has an observation plan or a named follow-up. For instrumented builds, link the event definition.
- [ ] For a planned playtest, the [dry run](playtest-readiness.md) passes before confirming recruits. The remaining checks pass before play.
