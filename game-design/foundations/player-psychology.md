# Player Psychology

The motivation models of this handbook. A decision "for the player" names the need or motivation that it serves, in these terms.

## Default Approach

| Question | Model |
|---|---|
| Why does play satisfy? | self-determination theory (SDT) |
| Which satisfaction does this audience seek? | the Quantic Foundry motivation profile |
| How hard should the game push at this moment? | flow |

Another model needs the questions and the DDR in [frameworks-and-models.md](../decisions/frameworks-and-models.md).

### The Three Needs

Perceived autonomy and competence in the game predict enjoyment, preference for future play and changes in well-being. Relatedness independently predicts enjoyment in multiplayer games ([Ryan, Rigby & Przybylski, "The Motivational Pull of Video Games", *Motivation and Emotion* 30, 2006](https://link.springer.com/article/10.1007/s11031-006-9051-8)). Of the available models, this one has the strongest academic basis. The PENS model comes from the same work. The study also tied both competence and autonomy to intuitive controls, so [control quality](game-feel.md) is motivation work.

Review each system against the needs:

- **Competence:** the player feels effective. The game delivers it through readable feedback and a mastery curve. See [core-loops.md](core-loops.md#fun-as-learning) and [game-feel.md](game-feel.md).
- **Autonomy:** the player has a meaningful choice of goals and approach. Forced paths, a single dominant strategy and engagement mechanics that interrupt all spend autonomy. Work on [viable options](../disciplines/difficulty-and-balance.md#viable-options-and-counterplay) is autonomy work.
- **Relatedness:** the player matters to others, who can be people or believable NPCs. Budget for it only where the design has a social surface. A single-player game does not fail a review without it.

A feature that serves none of the three is a candidate for a cut, not for more polish.

### Motivation Profiles

Describe an audience with the Quantic Foundry model. It has 12 motivations in 6 correlated pairs (Action, Social, Mastery, Achievement, Immersion, Creativity) and comes from a large survey of players (Yee & Ducheneaut, [reference chart](https://quanticfoundry.com/2015/12/15/handy-reference/) and ["A Deep Dive into the 12 Motivations", GDC 2019](https://gdcvault.com/play/1025742/A-Deep-Dive-into-the/)).

- Motivations are continuous dimensions, not buckets. An audience is a profile: high Mastery, medium Immersion, low Social. It is never "our players are Achievers".
- Write the profile during [concept intake](../checklists/concept-intake.md) and pillar work, so that scope debates can refer to it. A feature for a motivation that ranks low is off-profile until an explicit pillar change says otherwise.
- [Bartle's 1996 taxonomy](https://mud.co.uk/richard/hcds.htm) (Achiever, Explorer, Socializer, Killer) is historical vocabulary, not a design input. It comes from observation of MUD players, not from psychometrics, and Bartle himself warned against generalizing it beyond virtual worlds. Use it to read older literature. Never segment a modern audience with it.

### Flow And Challenge

Optimal experience needs a balance of challenge and skill, clear goals, focused attention and continuous feedback. Too much challenge gives anxiety. Too little gives boredom ([Csikszentmihalyi, *Flow: The Psychology of Optimal Experience*, 1990](https://archive.org/details/flowpsychologyof00csik)). For games, Jenova Chen adds: keep players inside this flow channel, and prefer choices with which players select the difficulty themselves over hidden adjustment by the system (["Flow in Games"](https://www.jenovachen.com/flowingames/Flow_in_games_final.pdf)).

- Each difficulty curve is a claim about the flow channel. Challenge follows the skill that the game has taught, in the order in which it taught it. [difficulty-and-balance.md](../disciplines/difficulty-and-balance.md) owns the tuning and the policy on hidden adjustment.
- Clear goals and continuous feedback are conditions of flow. [Onboarding](../disciplines/ux-and-onboarding.md) and readability are therefore motivation work, not cosmetic work.

### Use The Models With Care

- The models describe tendencies in populations. They do not predict one playtester, and they never override observed behavior.
- A model gives a hypothesis, and a [playtest](../quality/playtesting.md) checks it. "Our audience is high in Mastery, so they will tolerate this failure rate" must be tested.
- When telemetry and the model disagree, the model loses. Pair the telemetry with observed sessions before you rewrite the profile.
- Engagement that satisfies the three needs lasts. Engagement that interrupts or obligates the player spends autonomy and shows up as churn. If you cannot say which need a retention mechanic serves, take it to design review. Do not ship it by default.

## Common Mistakes And Forbidden Patterns

- "Players will love it", with no need or motivation named. Such a claim cannot lose a scope debate.
- A challenge spike above the taught skill. It is an anxiety exit, not "hardcore appeal".
- Obligation or interruption defended as engagement: appointment pressure, loss for absence.
- SDT, flow or the profile cited from memory instead of from the sources above.

## Verification And Proof

- Concept intake or the pillars document has the profile as ranked continuous dimensions. It names the source of the ranking: data on comparable titles, a survey, or an assumption that is flagged for a test.
- Each major system names the needs that it serves. A feature that serves none has a cut-or-justify note.
- Each motivation claim that shaped a decision has a playtest hypothesis or a telemetry question.
- In the [difficulty curve](../recipes/tune-a-difficulty-curve.md), each step of challenge maps to a skill that the game demonstrably taught earlier.
