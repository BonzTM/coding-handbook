# Live Tuning And Telemetry

Rules for games that measure and adjust after release. Game analytics finds patterns in player data and uses them for design and production decisions ([Seif El-Nasr, Drachen & Canossa, eds., *Game Analytics: Maximizing the Value of Player Data*, Springer 2013](https://link.springer.com/book/10.1007/978-1-4471-4769-5)).

## Default Approach

| Concern | Default |
|---|---|
| Instrumentation | events that answer a written design question |
| Tunable values | remote parameters with defaults that are committed in the client |
| Rollout | a written hypothesis, then a segment, then all players. One experiment for each value at a time |
| Interpretation | telemetry paired with a qualitative source |
| Data | the minimum for the question, no personal data in events, aggregates where the question allows |

### Instrument A Question

- Start each event as a written question about a pillar or a known risk. Name the metric, the decision that it informs, and the threshold that would cause a change. Do not ship an event that no question owns. "Collect everything, ask later" leads to few decisions and is a privacy liability.
- Start from this set: session start and end; progress at checkpoints (start, complete, fail and quit); economy transactions with source, sink and resulting balance; steps of the onboarding funnel.
- Each event has a stable schema: name, schema version, session ID, build ID, active config version, parameters. Never change the meaning of an event in place. Raise the version, so that comparisons with the past stay valid.
- Keep raw player identifiers, chat and free text out of the parameters. The question is about populations, not persons. [data-handling.md](../../platform/process/data-handling.md) has the general rules for personal data.

### Remote Values

- Ship tunable parameters through remote config, and test a change on a segment before all players get it ([GameAnalytics on remote configs](https://gameanalytics.com/blog/live-ops-remote-configs-ab-testing-games)). Only the numbers of the [balance spec](../templates/balance-spreadsheet-spec.md) are tunable: costs, rewards, drop rates, timers, difficulty scalars. Never logic or content.
- Commit a default for each value in the client. The client plays correctly when the fetch fails. A game that needs the config service to start is forbidden.
- Limit each server value to a committed range in the client. Bad config gives a badly tuned game, never a broken one.
- Log the active config version with each event, so that you can reconstruct any cohort and attribute any change.
- A live tuning change is a design change. It gets the same review as a code change and updates the balance workbook in the same change. If it moves a promise at pillar level, write a [DDR](../decisions/design-decision-records.md).

### Experiments

Telemetry with large A/B and multivariate tests is the established way to tune retention in live games ([GDC Vault](https://gdcvault.com/play/1016149/Optimization-of-Online-Games-through), [practitioner article](https://www.gamedeveloper.com/business/a-b-tests-for-analysing-liveops-part-1)).

- Before the launch, write one hypothesis: the variant, the decision metric, the expected direction, cohort size, minimum run length, and the rule to ship or kill.
- Keep to the decision point. If you look early and ship the leading arm, noise becomes policy. Questions about retention need the full day-7 or day-30 window.
- Never run two experiments at once on the same value or the same funnel step. You could not attribute the result.
- Close an experiment completely. The winning arm becomes the committed default. Delete the losing arm and the flag in the same change.

### Pair Numbers With Sessions

- Telemetry shows what players do, not why. Accept a change as an improvement only when at least one qualitative source explains the movement of the metric: a playtest, a review of session recordings, or structured player feedback.
- An anomaly in a metric is a hypothesis, not a finding. Run a [session](../quality/playtesting.md), record the reason in a report, and then tune.
- The other direction also applies. A playtest observation that causes a tuning change names the telemetry that will confirm the fix at scale.

### Ethical Guardrails

- Measure to deliver what the [pillars](../foundations/design-pillars-and-vision.md) promise. Optimizing spending and session time against the interest of the player is forbidden. Engagement metrics serve the design, not the reverse. See the [needs of players](../foundations/player-psychology.md#use-the-models-with-care).
- Each arm of an experiment is a variant that you would ship to every player. Do not run a "just to see" arm that you would not defend in public.
- Pair each engagement metric with a counter-metric: churn, refund or complaint rate, or the tails of the session length. A change that harms a minority then cannot count as a pure win. This is a convention of this handbook.
- Honor the consent rules of the platform. Never make the game worse for a player who opts out of telemetry.
- Never cut an accessibility option because few players use it. Usage measures reach, not necessity.

## Common Mistakes And Forbidden Patterns

- An experiment arm that tests how much friction or spending players tolerate.

## Verification And Proof

- Each event maps to a written question with a metric, a decision and a threshold.
- The client starts and plays a full session with the config fetch forced to fail.
- A sample of the event stream shows the schema version, build ID and config version on each event, and no personal data.
- The experiment log has the hypothesis, arms, cohort, run length and decision rule, dated before the launch.
- Each shipped tuning change names its qualitative source and its workbook update.
- Closed experiments leave no flags or losing arms in the client.
