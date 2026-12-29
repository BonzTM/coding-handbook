# Difficulty And Balance

The method for balance, the shape of the difficulty curve and the policy on dynamic difficulty.

## Default Approach

Classify the system first. The two kinds need different tools.

| Kind | Meaning | Examples | Tool |
|---|---|---|---|
| Transitive | some options are strictly better, and they cost more | RPG gear tiers, upgrade tracks | cost curves |
| Intransitive | options beat each other in a cycle | matchups, unit counters | viable options with counterplay |

- The method is Ian Schreiber's ([Game Balance Concepts, Level 3](https://gamebalanceconcepts.wordpress.com/2010/07/21/level-3-transitive-mechanics-and-cost-curves/), expanded in Schreiber & Romero, *Game Balance*, CRC Press 2021). The rules for competition are [David Sirlin's](https://www.sirlin.net/articles/balancing-multiplayer-games-part-2-viable-options).
- Numbers live in the committed [balance model](../templates/balance-spreadsheet-spec.md), not in heads or in scattered engine defaults.
- [economy-and-progression.md](economy-and-progression.md) owns the resources that a curve prices.

### Cost Curves

- **List each cost and benefit of each object.** A cost is everything that the player gives up: resource price, opportunity cost, drawback, setup. A benefit is everything that the player gains. Hidden terms are the usual source of "mystery" imbalance.
- **Plot cost against benefit and fit the curve.** Place a new object on the curve first. Tune it by hand second. A point above the curve buys more modeled benefit than expected. Check omitted costs and actual choices before concluding that an option dominates.
- **Check the late game separately.** Schreiber describes several possible curves, including “sudden jumps or changes at certain thresholds” ([Level 3](https://gamebalanceconcepts.wordpress.com/2010/07/21/level-3-transitive-mechanics-and-cost-curves/)). Fit a separate segment only when the intended pacing and evidence support a different slope or threshold.
- **Use one curve for each resource domain.** Objects with different currencies or ways to acquire them need an explicit exchange assumption before they share a curve. That rate is an economy decision.
- **Commit the curve.** Each term has a named column, so that a reviewer can recompute the position of any object. A change of the curve needs a [DDR](../decisions/design-decision-records.md).

### Viable Options And Counterplay

- **Keep many options viable.** A strictly dominant move destroys strategy, because each decision that includes it stops being a decision. Look for dominance first and for dead options second.
- **Define fairness at the start.** Sirlin: "players of equal skill have an equal chance to win, no matter their start conditions." Characters, factions and loadouts can differ. The chance to win at equal skill cannot.
- **Build counter relationships on purpose.** With a rock-paper-scissors structure, Schreiber keeps several options viable without the same price. The weakness of each option is the job of another.
- **Check the response to the counter.** For a designed counter-cycle, this handbook asks for three live options across the interaction. Count the responses available to both sides. [Sirlin](https://www.sirlin.net/articles/balancing-multiplayer-games-part-2-viable-options) describes the layers of prediction and gives an example where “you and your opponent each have two options”.
- **Make each counter executable.** A counter that the player cannot see coming, cannot afford or cannot execute at realistic skill is not a counter. See [readability](../foundations/game-feel.md#readability-over-spectacle) and [signs](ux-and-onboarding.md#signs-and-feedback).

### Difficulty Curve

- **Follow skill.** The curve stays in the [flow channel](../foundations/player-psychology.md#flow-and-challenge). It rises as skill rises, with deliberate rest valleys.
- **Teach before you test.** A spike is legitimate only after the game has introduced the skill and let the player practice it. [level-design.md](level-design.md#introduce-develop-twist-prove) has the order inside a level.
- **Let players select the challenge inside the game.** Offer optional hard routes, skippable challenges, loadout risk ([Jenova Chen, "Flow in Games"](https://www.jenovachen.com/flowingames/Flow_in_games_final.pdf)). Do not rely on a menu setting alone.
- **Tune from evidence.** Use clusters of fail points, completion times and quit points from [playtests](../quality/playtesting.md) and, after launch, from [telemetry](../operations/live-tuning-and-telemetry.md). [tune-a-difficulty-curve.md](../recipes/tune-a-difficulty-curve.md) has the steps.
- **Difficulty options can improve access.** The [Game Accessibility Guidelines](https://gameaccessibilityguidelines.com/offer-a-wide-choice-of-difficulty-levels/) call them a “good first step in accessibility”. Keep [accommodations](accessibility.md) available independently at every difficulty.

### Dynamic Difficulty Policy

Dynamic difficulty adjustment (DDA) is contested. When players notice hidden adjustment, it can feel patronizing. They can exploit it wherever score or skill counts, and competitive designers broadly reject it.

- The default is visible difficulty options and points of self-selection.
- Hidden adjustment (rubber-banding, adaptive spawns, pity timers) needs a DDR. The DDR states what is adjusted, the bounds, why visibility would harm the experience, a justification from the genre and a review of exploits.
- Never use hidden adjustment in a player-versus-player mode or with a leaderboard. It breaks the definition of fairness above.
- Each adjuster has a floor and a ceiling in the balance model. It can help a player who struggles, but it cannot erase the challenge or push a skilled player past the tuned curve.

## Common Mistakes And Forbidden Patterns

- Transitive content without a committed curve, so that each new object is priced by argument instead of arithmetic.
- Extrapolating the early curve or forcing a late-game breakpoint without checking the data.
- A higher price for a strictly dominant option. Dominance is a structure problem before it is a number problem. Add a counter.
- Counting menu options without checking which responses a player can execute.
- Balance through identical options. That is the last resort. The goal is equal win chance, not equal stats.
- Any dynamic adjustment in a competitive or leaderboard mode, or hidden adjustment that is used to mask a broken curve.
- A reaction to one loud complaint or forum thread instead of clustered evidence.

## Verification And Proof

- Each object that needs balance is in the workbook with all cost and benefit terms, and a reviewer can recompute its position.
- For each intended counter, a playtest or simulation shows that the counter wins the matchup at realistic skill. The cycle has at least three live options.
- Inspect pick, win and usage outliers by skill and matchup. Record a [counterexample or failing scenario](../quality/simulation-and-scenario-testing.md) for suspected dominance. Resolve outliers or document why they stand.
- Each chapter or level has fail-point and quit-point data from sessions, reviewed against the intended curve.
- Each hidden adjustment has a DDR with its scope and bounds, and its floor and ceiling are in the balance model.
- Each live change went through the [segment-first rollout](../operations/live-tuning-and-telemetry.md), and its note names the metric that justified it.
