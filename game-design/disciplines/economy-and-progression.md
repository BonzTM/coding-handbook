# Economy And Progression

Rules for resources and for the pace of progression.

## Default Approach

- Treat each quantity that accumulates (currency, XP, materials, energy, upgrade tiers) as part of one internal economy: "the flow of tangible and abstract resources" ([Adams & Dormans, *Game Mechanics: Advanced Game Design*, ch. 5](https://www.oreilly.com/library/view/game-mechanics-advanced/9780132946728/ch05.html)). Design flows, not isolated rewards.
- Before a resource ships, the [balance spec](../templates/balance-spreadsheet-spec.md) lists its faucets, its sinks, its intended net flow for each session and the player desire that it serves.
- This page owns the structure. [difficulty-and-balance.md](difficulty-and-balance.md) owns the numbers: drop rates, prices, XP tables. [balance-an-economy.md](../recipes/balance-an-economy.md) has the steps.

### Faucets, Pools And Sinks

| Part | Role | Examples |
|---|---|---|
| Faucet | a resource enters | quest rewards, loot, harvesting, timed grants |
| Pool | it accumulates | wallets, inventories, XP totals |
| Sink | it leaves permanently | fees, repair, consumables, decay, crafting inputs |

- Balance the flows. If faucets outrun sinks, the currency inflates until it is worthless (["The F-Words Of MMOs: Faucets"](https://www.gamedeveloper.com/design/the-f-words-of-mmos-faucets)).
- Ship each faucet with at least one sink for the same resource, in the same release.
- Trade between players and reversible conversions are not sinks. Only permanent removal counts.
- Plan sinks before launch. Ultima Online had an open economy without adequate drains and had to add sinks later, such as item decay and goods that only NPCs sell ([Gold sink](https://en.wikipedia.org/wiki/Gold_sink)). Players experience a new sink in a live game as a nerf.

### Value Chains

- Build each resource as a value chain: a faucet, transformations (crafting, conversion, upgrade), and a final sink that delivers something the player wants ([Daniel Cook, "Value chains"](https://lostgarden.com/2021/12/12/value-chains/)).
- Trace each chain to a [motivation](../foundations/player-psychology.md): mastery, status, self-expression, progress. If it ends in nothing that the player values, the pool becomes clutter. Fix the chain or cut the resource.
- Keep chains short. Each step must be tuned and taught. Add a step only when it creates a decision, not just a click.
- Start with one currency. Each further one multiplies the flows to audit. Add one only when players must earn and spend it on its own cadence, and record the reason in a [DDR](../decisions/design-decision-records.md).

### Model Before You Build

- Diagram and simulate the economy before you write game code. The Machinations language (pools, sources, drains, converters, gates) exists for this (Joris Dormans, 2012, and [Ernest Adams, "Machinations, A New Way to Design Game Mechanics"](https://www.gamedeveloper.com/design/the-designer-s-notebook-machinations-a-new-way-to-design-game-mechanics)). A spreadsheet simulation is the default. [frameworks-and-models.md](../decisions/frameworks-and-models.md) says when to use the machinations.io tool.
- Simulate at least three profiles: a median player at the intended pace, a no-spend floor player, and a maximum-efficiency optimizer that runs each faucet at its cap. If the pool of the optimizer grows without a bound, the economy is broken before launch.
- Record the spending policy separately from session frequency. A no-spend run skips optional purchases. Include unavoidable costs. For the optimizer, respect mutually exclusive actions and time limits. State the horizon and an acceptable pool range for each profile before the [comparison](../quality/simulation-and-scenario-testing.md).
- Simulate in game-hours and sessions, not in ticks. "How many sessions to afford the tier-2 upgrade?" is then a number that you can design.
- Keep the simulation next to the balance spec. Run it again for each faucet or sink change, before the change merges.
- A simulation predicts. Only a [playtest](../quality/playtesting.md) confirms the pace.

### Progression And Interest Curves

- Pace progression as an interest curve, not as a steady ramp: open with a hook, alternate peaks with rest valleys, and rise to a climax. The pattern is the same for a session, a level and the whole game ([Jesse Schell, *The Art of Game Design*, 3rd ed., chapter on interest curves](https://www.routledge.com/The-Art-of-Game-Design-A-Book-of-Lenses-Third-Edition/Schell/p/book/9781138632059)).
- Progression is the delivery schedule for new patterns, and a game with [no more patterns to teach](../foundations/core-loops.md#fun-as-learning) is boring. Unlock something new before the player has mastered the current tools.
- An unlock changes what the player does. A +5% stat is a pool transaction. A new verb or a new decision is progression.
- Chart the time to each unlock at the simulated median pace against the interest curve. A long flat stretch is grind. Fix it in the model, not with a faucet buff after launch.
- Difficulty rises with player power. Otherwise progression cancels itself. See [difficulty-and-balance.md](difficulty-and-balance.md#difficulty-curve).

### Inflation Watchpoints

These rollout and monitoring steps apply to live economies. For offline games, use model output and observed play to check resource flows.

- From day one, [measure](../operations/live-tuning-and-telemetry.md) faucet volume, sink volume and net flow for each currency and cohort, the distribution of pool sizes over time, and the sink participation rate.
- Watch the wealthiest cohort, not the median. Inflation starts there, and new prices against those stockpiles punish everyone else.
- A sink that nobody uses has one of two causes. Its output is not desired, or the resource is so abundant that spending it means nothing.
- Ship economy values as tunable configuration, so that rates can change without a client update.
- Prefer wider sinks to smaller faucets when you correct live inflation. Players experience a faucet cut as lost income, but a desirable sink removes currency voluntarily. Pair the correction with a playtest or player research before and after, because telemetry does not say why.

## Common Mistakes And Forbidden Patterns

- "The quest gives 50 gold", with no model of where the 50 gold goes.
- An economy balanced only for the median player. The optimizer defines the real economy.
- A silent faucet cut in a live game, with no telemetry baseline and no follow-up measurement.

## Verification And Proof

- Each resource has a complete row in the [balance spec](../templates/balance-spreadsheet-spec.md).
- The simulation is checked in next to the spec and ran again for the current change.
- Plot pools and check drift for median, no-spend and optimizer runs against the declared limits. For an indefinitely repeating source, identify the cap, expiry or other rule bounding accumulation. A finite run alone cannot prove that bound.
- The chart of time to each unlock has no unplanned flat stretch against the interest curve.
- Playtest evidence shows that the pace of real players is within tolerance of the simulated median.
- For live economies, telemetry emits faucet, sink and net flow for each currency and cohort, and the dashboard shows the sink participation rate.
- For live economies, values load from configuration. The proof is one rate changed without a client rebuild.
- The [design review](../checklists/design-review.md) confirmed that each step of each value chain creates a decision.
