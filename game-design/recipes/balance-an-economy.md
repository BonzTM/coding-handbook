# Recipe: Balance An Economy

Use this to add, remove or retune a resource, currency, reward source or spend point. [economy-and-progression.md](../disciplines/economy-and-progression.md) owns the rules.

## Files To Touch

- the [balance workbook](../templates/balance-spreadsheet-spec.md)
- the flow diagram of pools, faucets and sinks
- for live economies, the [telemetry](../operations/live-tuning-and-telemetry.md) spec for the inflation indicators
- a [DDR](../decisions/design-decision-records.md), if the change touches an economy invariant

## Steps

1. Model the change as flows in the diagram. Name each faucet and each sink of the resource. A faucet without a sink further down is a defect, not a tuning problem.
2. Enter the costs and benefits of each changed object in the workbook, and plot them against the [cost curve](../disciplines/difficulty-and-balance.md#cost-curves). An object off the curve shows a price or a modeling assumption to investigate. Document a deliberate deviation.
3. Run the model for a fixed number of sessions under the median, no-spend and optimizer policies. Record drift and pool history for each. Use the [balance experiment](run-a-balance-experiment.md) to compare revisions.
4. Tune until the drift is in the target band. If too much flows in, prefer more or wider sinks to smaller faucets.
5. Check the predicted unlock pace against a [playtest](run-a-playtest.md). Investigate any gap outside the stated tolerance.
6. Record the predicted drift and rationale in the workbook before rollout. Link the DDR if an invariant moved.
7. Export the reviewed values. For live economies, check the [inflation indicators](../disciplines/economy-and-progression.md#inflation-watchpoints) and test the segment before [global rollout](../operations/live-tuning-and-telemetry.md).

## Invariants To Preserve

- Each faucet has at least one reachable sink.
- The workbook is the single source of values. Shipped configs are exported from it, never edited by hand.
- No purchase is strictly dominant, and the counter relationships between options stay intact.
- The pace of progression changes only when the change intends it and the DDR says so.

## Proof

- workbook results for median, no-spend and optimizer policies against the declared drift and pool bounds
- a playtest report comparing actual unlock pace with the predicted median
- the plot of the cost curve with each changed object on it, or its deviation documented
- for live economies, inflation indicators on the telemetry dashboard before the values ship
- for live economies, segment result reviewed before global rollout
