# UX And Onboarding

Rules that get players into the core loop without a manual. Game UX is not menus and fonts. It covers everything between the intent of the player and the response of the game, and it builds on how perception, attention and memory work ([Celia Hodent, *The Gamer's Brain*, CRC Press 2017](https://thegamersbrain.com)).

## Default Approach

- Each UX decision is a testable claim about player behavior. Prove it in a [playtest](../quality/playtesting.md). Record who encountered the problem, under what conditions and which audiences remain untested.
- Define the [core loop](../foundations/core-loops.md) in writing before you design its tutorial.

### Usability And Engage-Ability

Hodent splits game UX in two. Keep the parts separate in reviews, because the fixes differ.

| Part | Question | A failure looks like | Fix with |
|---|---|---|---|
| Usability | Can players do what they intend? | confusion, misclicks, "I didn't know I could do that" | this page |
| Engage-ability | Do players want to keep doing it? | boredom, churn despite full comprehension | [player-psychology.md](../foundations/player-psychology.md), [game-feel.md](../foundations/game-feel.md), [difficulty-and-balance.md](difficulty-and-balance.md) |

- Diagnose usability first. A player who cannot read the screen cannot be motivated by it.
- Never fix usability with an engage-ability tool. Juice on a button that players cannot find is [noise](../foundations/game-feel.md#juice-budget).
- Never fix engage-ability with a usability tool. If players understand the loop and still quit, tooltips change nothing.

### Signs And Feedback

- Each interactive element has a sign (it looks actionable before the touch) and feedback (the game responds visibly within the same beat as the input). It is a usability defect if one is missing, not a gap in the polish.
- Keep three channels apart:
  1. **Signs** show what can be done: silhouette, color, animation, placement.
  2. **Feedback** confirms what was done: sound, particle, number, state change.
  3. **Feedforward** shows what will happen: telegraphs, range indicators, ghost previews.
- A state change that the player must act on uses at least one visual and one audio channel. [accessibility.md](accessibility.md) has the full requirement.
- Scale feedback with consequence. Keep hitstop, screen shake and full-screen flashes for the events that matter most. Feedback [never hides the game state](../foundations/game-feel.md#readability-over-spectacle).
- Prefer signs in the world to UI overlays. Use light, geometry and visual language before words or markers. See [level-design.md](level-design.md#guidance-without-words).

### Onboarding Rules

These come from George Fan, ["How I Got My Mom to Play Through Plants vs. Zombies", GDC 2012](https://gdcvault.com/play/1015541/How-I-Got-My-Mom).

1. **Teach by doing.** The player experiments in a controlled place inside the game. A screen of text before play is a design failure.
2. **Use few words.** Teach with visuals first. For each sentence of a tutorial, ask "what would the player fail to learn without it?" Cut the rest.
3. **Introduce one element at a time.** Fan's guideline is about one new element every few levels. Never introduce two systems in the same beat.
4. **Use what players already know.** Conventions of the genre and platform and real-world metaphors are free teaching. Explain only what is new.
5. **Structure each introduction** as [introduce, develop, twist, prove](level-design.md#introduce-develop-twist-prove).
6. **Set no trap for players who skip.** What a skippable tutorial teaches stays discoverable later through signs and feedback.
7. **Continue after the first minutes.** A system that arrives in the middle of the game (crafting at hour three, a new faction currency) is taught in the same way.

### Cognitive Load

- Working memory and attention are scarce. Design for those limits, not for what the team finds obvious.
- Each new element in a beat costs one: a mechanic, a resource, a control, a UI region, a word. Split a beat that costs more than one.
- Spread learning over sessions. Retention is a returning player who uses the mechanic unprompted, not a completed tutorial.
- Reduce the load with defaults, not with documentation: safe starting choices, advanced options that appear later, and interfaces that show only what the current decision needs.
- The team cannot judge the load, because it knows the game. Only [fresh testers](../quality/playtesting.md#recruiting) can. Each one is spent after one session, so reserve them for onboarding tests.

## Common Mistakes And Forbidden Patterns

- An unskippable tutorial for veteran players.
- A tooltip that patches a confusing mechanic. Fix the sign or the feedback that failed.
- Tutorial completion rate as a measure of comprehension. Completion proves exposure, not learning.

## Verification And Proof

- A [fresh-tester session](../recipes/run-a-playtest.md) covers onboarding before each milestone, with no hints from the facilitator.
- It passes when the tester reaches the core loop, completes it once without help, and says in their own words what they tried to do at each step.
- A returning tester uses each taught mechanic unprompted in a later session. A mechanic that must be taught again was not taught.
- Check each interactive element for a sign and for feedback. Log a miss with the same severity as functional bugs.
- Track tutorial reach, first unprompted use and first loop completion in the session report. For [instrumented builds](../operations/live-tuning-and-telemetry.md), compare drop-off by step and investigate unexpected patterns in the next fresh-tester session.
- An onboarding change without a [report](../templates/playtest-report.md) from a fresh-tester session is unverified.
