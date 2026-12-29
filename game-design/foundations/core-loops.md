# Core Loops

The core loop is the repeatable cycle of action and feedback that each mechanic, level and economy depends on. A concept without a stated loop is not a design yet.

## Default Approach

Name the loop in one sentence of player verbs before you write mechanics, content or story: "scout, fight, loot, upgrade, scout deeper". Practitioners call it "the primary game system or mechanic that defines your title" ([Game Developer on the core loop](https://www.gamedeveloper.com/business/why-the-core-gameplay-loop-is-critical-for-game-design)).

### Three Frequencies

The same shape recurs at several frequencies. Each loop must close: the player returns to the start with something changed ([GameAnalytics on core loops](https://gameanalytics.com/blog/how-to-perfect-your-games-core-loop)).

| Loop | Cycle time | What repeats | See also |
|---|---|---|---|
| Moment | seconds | input, response, readable feedback | [game-feel.md](game-feel.md) |
| Session | minutes to an hour | goal, challenge, reward, next goal | [level-design.md](../disciplines/level-design.md) |
| Meta | days to weeks | accumulate, unlock, return stronger | [economy-and-progression.md](../disciplines/economy-and-progression.md) |

- Design the moment loop first, and prove in a [prototype](../quality/prototyping.md) that it is fun. Only then build progression, retention or monetization on it. A meta loop cannot rescue a moment loop that is not worth repeating.
- State what each loop feeds into the one above it. Loot from the moment loop pays for the meta loop, and meta upgrades change the moment loop. A loop that feeds nothing is decoration.

### Skill Atoms

Break the loop into skill atoms. An atom is the smallest cycle in which a player gains a skill ([Daniel Cook, "The Chemistry of Game Design"](https://lostgarden.com/2021/03/13/the-chemistry-of-game-design-2/)).

1. **Action:** the player gives an input or makes a decision.
2. **Simulation:** the rules compute a result.
3. **Feedback:** the player can perceive the result.
4. **Modeling:** the player learns something and acts again, better.

- Chain the atoms into a graph that shows which skill is a prerequisite for which. Cook's claim is that this map shows where players get lost and fail to master a skill. Use it to place teaching moments and to write playtest probes.
- An atom with weak or absent feedback is broken, because the player acted and learned nothing. Fix the feedback before you tune the numbers.

### Fun As Learning

The working theory of this handbook is Raph Koster's. Fun is the act of learning new patterns. The brain chunks the patterns that it has mastered, and a game with no more patterns to teach becomes boring ([*A Theory of Fun for Game Design*](https://www.theoryoffun.com/press.shtml)).

- Each iteration offers a pattern that the player still learns, or a meaningful variation of a mastered one. "More of the same, with bigger numbers" is stalling.
- A game ends when its patterns are exhausted, not its content. Budget for that.
- [player-psychology.md](player-psychology.md) owns the other motivations.

### Loops And Arcs

Loops are repeatable systems that players master. Arcs are content that players consume once: story beats, set pieces, levels made by hand ([Daniel Cook, "Loops and Arcs"](https://lostgarden.com/2012/04/30/loops-and-arcs/)).

- Money for a loop buys hours that players replay. Money for an arc buys each hour once. Know which one each line of the content plan is.
- Arcs are legitimate. They carry [narrative](../disciplines/narrative-integration.md) and pacing. But a game that engages only through arcs has a content treadmill, not a core loop. That is a [scope risk](../operations/scoping-and-production.md#content-and-systems-budget).
- When a pitch claims "40 hours of gameplay", ask how many are loop hours and how many are arc hours. They have different prices.

### The Loop Diagram

From loop design on, each game has a loop diagram of one page. At intake, one sentence is enough. The diagram shows how player actions feed each other. It is not a detailed spec. It belongs on the [one-page design](../templates/one-page-gdd.md).

```text
        +--> fight enemies --> collect loot --+
        |                                     |
   choose route                          spend on upgrades
        ^                                     |
        +------- return stronger <------------+
```

- Nodes are player verbs. Edges are what flows between them: resources, unlocks, information. Label or delete an edge without a label.
- Draw the moment loop, the session loop and the arrows that connect them. Draw the meta loop only if the game has a real one. Otherwise write "no meta loop".
- Resource flows on the diagram agree with the economy model.
- [design-a-core-loop.md](../recipes/design-a-core-loop.md) has the steps, with the paper-first fidelity check.

## Common Mistakes And Forbidden Patterns

- A loop that does not close: a reward that feeds nothing, or an upgrade that changes nothing in the next iteration.
- Arc content that is called replayability.
- A diagram that is secretly a full spec: ten pages of flowcharts with UI states and edge cases.

## Verification And Proof

- The loop is one sentence of player verbs. The team repeats the same sentence unprompted.
- Each node of the diagram is a player verb, and each edge has a label.
- For each frequency, name what it feeds into the one above. Cut or connect a loop that feeds nothing.
- For each skill atom, name the action, the rule, the perceivable feedback and the skill. An atom that misses one of the four is defective.
- A gray-box prototype of the moment loop alone, without meta loop, arcs or polish, is worth ten consecutive iterations to a fresh playtester. If it is not, stop and redesign before you add anything.
- Classify each line of the content plan as loop or arc. The split matches the replayability claim of the pitch.
