# Simulation And Scenario Testing

Replay a specific situation to check what a rule changed. Use observed play and a debrief to assess what players understood or felt.

## Default Approach

### Choose The Cheapest Useful Test

Use a repeatable scenario when a tuning decision depends on recreating the same situation, or when a failure is costly to rediscover. Start with a written setup and moves, a spreadsheet, or a saved position. Automate repeated work when it pays for itself. Keep [paper prototypes](prototyping.md) disposable.

Kyle Kukshtel asks “how easily can you save and load an exact state in your game?” ([Your Game Is A Harness](https://kylekukshtel.com/ai-harness-engineering-game-development-claude-code), “Deterministic State” and “Addressable State”). This handbook uses that question to choose the test.

| Question | Evidence | Limit |
|---|---|---|
| Does a proposed rule meet its numeric target? | Model the flow or matchup under explicit assumptions. | A model can disagree with the build. |
| Does the build resolve these actions correctly? | Restore a known position and replay ordered actions through the game's rules. | One passing path says nothing about untested choices. |
| Will players recognize and use the opportunity? | Observe the target audience in a [playtest](playtesting.md). | An action script already supplies the choice. |

### Compare Like With Like

- Name one hypothesis, one change, a target and something that must stay intact. Set units, tolerances and the stopping point before running either version.
- Record the model or build, rules and data revisions, starting state, ordered actions or decision policy, and any random inputs. Save the relevant random state for a mid-run restart. A seed alone describes the start of a sequence.
- Replay fixed actions to check a specific transition. If legal choices can change, run the same decision policy on both versions and record the first different choice. Never silently substitute a legal move for a rejected one.
- For exact rules, repeat the baseline and check named outcomes at fixed steps. For variable outcomes, preselect a bounded sample, compare the same cases on both versions and report the spread and failures. Keep a separate set of cases for confirmation after tuning.
- Pick profiles for the question. A novice might miss a resource, a practiced player might recover, and an optimizer might repeat the highest-yield action. Define each behavior explicitly. [Economy work](../disciplines/economy-and-progression.md) retains its own minimum profiles and workbook evidence.

### Keep The Failure

Keep the smallest setup that still reproduces an unexpected result. Record the expected rule, the observed divergence and the repair. Run it again when the relevant rule or data changes. Review intentional changes to expectations alongside the design decision. Preserve the previous result.

## Common Mistakes And Forbidden Patterns

- Counting a timeout, missing run or incompatible save as a pass.
- Claiming a strategy is viable because it beat one scripted opponent.
- Using a screenshot difference, simulated win rate or scripted completion to certify readability, fairness or fun.

## Verification And Proof

- A second reviewer can repeat the comparison from the [scenario record](../templates/scenario.md) and identify the first divergence or reproduce the reported range.
- The [balance experiment](../recipes/run-a-balance-experiment.md) records failures and checks an unaffected case. An unstable baseline or missing evidence leaves the comparison inconclusive.
- Each experience claim links to observed behavior in a playtest report. Until then, mark that claim open.
