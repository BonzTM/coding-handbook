# Recipe: Tune A Difficulty Curve

Use this when evidence shows that the challenge is off the flow channel: a spike where players quit, a stretch that they coast through, or an onboarding segment that loses fresh players. [difficulty-and-balance.md](../disciplines/difficulty-and-balance.md) owns the rules.

## Files To Touch

- the `DifficultyCurve` tab of the [balance workbook](../templates/balance-spreadsheet-spec.md)
- the values under test (encounter stats, timings, resource grants), first in the workbook, then in the build
- the playtest [script](../templates/playtest-script.md) and [report](../templates/playtest-report.md) of the segment
- the [telemetry](../operations/live-tuning-and-telemetry.md) events that answer the questions of this curve, if the game is live
- a [DDR](../decisions/design-decision-records.md), only if the intended curve changes or hidden adjustment is introduced

## Steps

1. Write the intended curve before you touch a number. For each level or chapter, state the skill that it tests, its place relative to its neighbors, and the target evidence: attempts to clear, completion time, acceptable quit rate. Without that, nobody can refute "too hard".
2. Measure against it: attempts for each encounter, places of death or failure, completion time, retries and quit points. Before launch, observers count them in a [playtest](../quality/playtesting.md). In a live game, use telemetry events.
3. Find the hot spots. A spike is a cluster of failures or quits that several testers share, not one loud complaint. Completion times that are much too short mark a valley of boredom.
4. Diagnose each hot spot. Three causes look the same in the data:
   - **Teaching failure:** the spike tests a skill that the game never introduced. Change the order, not the numbers. See [level-design.md](../disciplines/level-design.md#introduce-develop-twist-prove).
   - **Readability failure:** the player cannot see the threat or the feedback. See [game-feel.md](../foundations/game-feel.md#readability-over-spectacle) and [ux-and-onboarding.md](../disciplines/ux-and-onboarding.md#signs-and-feedback).
   - **Tuning failure:** the numbers are wrong. Only this one is fixed with the steps below.
5. Change one variable at a time. Before the test, record the change and its predicted effect in the workbook. With several changes, you cannot tell which one worked. For repeatable encounters, [compare the changed and neighboring cases](run-a-balance-experiment.md) before spending a session.
6. Prefer a point of [self-selection](../disciplines/difficulty-and-balance.md#difficulty-curve) to a flatter curve: an optional hard route, a skippable challenge, a risk in the loadout. Hidden adjustment is not a tuning tool by default. It needs a DDR under the [policy](../disciplines/difficulty-and-balance.md#dynamic-difficulty-policy).
7. Match the [retest](run-a-playtest.md) to the question. Recruit fresh players for first encounters and onboarding. Use returning players with the intended skill for mastery and balance. Report these groups separately.
8. Compare the evidence with the intended curve. If the cluster is gone and the neighboring segments did not get worse, commit the value. Otherwise revert it, or repeat from step 5. In a live game, ship the value through the [segment-first rollout](../operations/live-tuning-and-telemetry.md).

## Invariants To Preserve

- The intended curve rises with skill and keeps its rest valleys. Tuning removes accidental spikes, not the designed ones.
- Each spike tests a skill that the game has taught and let the player practice.
- Fresh testers give any verdict on onboarding or on a first encounter. Data from veterans never signs off a first-time experience.
- Tuning values live in the workbook, never only in the build.

## Proof

- an entry in the intended curve for each affected segment, with target fail rate, completion time and quit rate
- a playtest report with fail points, retries and quit points for each encounter, and the diagnosed cause of each hot spot
- one workbook entry for each single-variable change, with the predicted effect and the observed result
- a re-test with the intended group shows the target cluster resolved and no regression in adjacent segments
- for live changes, the record of the segment rollout and the metric before and after
