# Recipe: Run A Balance Experiment

Use this procedure to compare a proposed rule or tuning change against the current design under [repeatable conditions](../quality/simulation-and-scenario-testing.md).

## Files To Touch

- A copy of [scenario.md](../templates/scenario.md) in `design/scenarios/` and any saved setup or action list it references.
- The [balance workbook](../templates/balance-spreadsheet-spec.md) for values and simulation results.
- The [playtest script](../templates/playtest-script.md) and [report](../templates/playtest-report.md) for the remaining player question.

## Steps

1. Write the prediction and the acceptable range in the scenario. Identify the one workbook change under test.
2. Select a target case and a neighboring case that must remain viable. Specify setup, strategy, run limits and comparison method for each.
3. Run the baseline twice from a clean start. Resolve unexpected differences before tuning.
4. Apply the candidate revision. Repeat the same cases. Log outcomes, rejected actions, timeouts and the first unexpected difference.
5. Compare each case with its own target. Keep, revise or revert the candidate. Preserve any reproducible failure as a regression case.
6. Test the remaining experience question with the [appropriate players](run-a-playtest.md). Record the finding separately from the mechanical verdict.

### Worked Example

Can a player who misses one harvest still reach shelter before winter? In this illustrative model, shelter requires six bundles by the end of turn four. Start empty. Harvest at most once per turn. The candidate raises the yield from one bundle to two. The design also requires that even a perfect run must wait until turn four to afford shelter. Track bundles before spending.

| Actions | Baseline | Candidate | Check |
|---|---|---|---|
| Harvest on turns 1, 3 and 4 | 3 bundles | 6 bundles | Recovery reaches six by turn four. |
| Harvest every turn | 4 bundles | 8 bundles | Six bundles by turn three violates the pacing target. |

The candidate lets the second player afford shelter on turn three. Reject it despite the recovery improvement. Keep both cases. A later playtest must still check whether new players notice the recovery opportunity.

## Invariants To Preserve

- Keep the inputs and acceptance criteria fixed across the comparison except for the named change.
- Follow the [economy recipe](balance-an-economy.md) for every affected faucet or sink. Run all required profiles even when the narrow case passes.

## Proof

- The record links both revisions, raw results, the verdict for each case and the next action.
- A retained failure fails on the affected revision and passes on the corrected one before closure.
- Experience claims cite the playtest finding or remain open.
