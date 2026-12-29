# Playtesting

The main proof of this handbook. A design claim that has not survived a playtest is a hypothesis.

## Default Approach

Set experience goals first. Then prototype, playtest and revise against them ([Fullerton, *Game Design Workshop*, 5th ed.](https://www.routledge.com/Game-Design-Workshop-A-Playcentric-Approach-to-Creating-Innovative-Games/Fullerton/p/book/9781032607009)). Playtest at each [prototype stage](prototyping.md). No stage gate passes without one.

### Session Types

Match the session to the question. The names are a convention of this handbook.

| Session | Use for | Testers |
|---|---|---|
| self and team test | does the mechanic function at all, daily iteration | the designers |
| fresh-tester (Kleenex) test | first-time experience, onboarding, discoverability, clarity | people who have never seen the game, used once for first exposure |
| target-audience test | do the experience goals land for the intended player | recruits who match the [audience profile](../foundations/player-psychology.md#motivation-profiles) |
| tuning test | difficulty curve, balance, economy pace after a change | returning testers with known skill. Familiarity is acceptable here |
| readiness smoke | does the build survive a session without blocking bugs | anyone, before each external session |

A self-test never replaces an external test. The team cannot see the game for the first time, so it cannot answer whether the game is clear, teaches itself and is fun.

### Session Protocol

Every moderated session follows the same fixed shape. Internal smoke checks establish readiness only.

1. **State the questions.** Write specific questions that a session can refute. Take them from [lenses](#questions-from-lenses), an open design decision or the unresolved findings of an earlier session. A session without questions produces anecdotes, not proof.
2. **Prepare the [script](../templates/playtest-script.md).** Fix the opening, tasks, time limits, observation items and debrief questions. Dry-run the whole session before confirming recruits.
3. **Complete [readiness](../checklists/playtest-readiness.md).** Match recruits to the question. Assign separate facilitator and observer roles. Confirm written consent for data use and any recording before play. Keep consent records separate from the design report.
4. **Run it silently.** One facilitator delivers the script. Observers log and never speak. Nobody coaches, explains or defends the design.
5. **Interview after play, not during it.** Ask the open questions of the script. Record the answers as claims, not as findings.
6. **Report within a day.** File the [report](../templates/playtest-report.md) and route each finding.

The opening says that you test the game and not the player, and that getting stuck is useful. Otherwise testers perform instead of playing.

### Recruiting

Fresh testers are a resource that you use up. A Kleenex tester, a term that Will Wright made popular, is used exactly once. Someone who has never seen the game shows where it confuses, and nobody can be a first-time tester twice ([Will Wright](https://www.masterclass.com/classes/will-wright-teaches-game-design-and-theory/chapters/playtesting), [practitioner article](https://www.gamedeveloper.com/business/gamedev-weekly-digest-02-the-power-of-anticipation-in-game-design-using-kleenex-testers)).

- **Keep a tester roster.** Restrict access and track prior exposure by participant ID. Keep contact details and consent records outside the project repository. [data-handling.md](../../platform/process/data-handling.md) has the general rules for personal data. A fresh tester who is spent on an unready build cannot be recovered.
- **Use fresh testers for onboarding questions.** Findings about the tutorial, the first session and discoverability are valid only from first-time players.
- **Teammates are never fresh.** The same applies to anyone who watched a session or a stream of the build. They remain useful for tuning.
- **Recruit for the audience, not for availability.** Friends and family answer "can anyone play this", not "does this land for our player".
- **Reuse testers for tuning and difficulty.** Their skill is then similar to that of the player after release.

### Observation Over Interrogation

Behavior is evidence. What players say is a claim about it. Usability failures (missed signs, misread feedback, overloaded attention) show in behavior, whether or not the player can describe them ([Hodent, *The Gamer's Brain*, 2017](https://thegamersbrain.com)).

- Log events against the items of the script: where players hesitate, what they never find, which attempts fail, where they die or quit, what they misread during effects, and visible emotional reactions with timestamps.
- At the scripted limit, record the task as incomplete. Offer to stop or move on. Log any blocker recovery or assistance and exclude assisted outcomes from unaided success counts.
- Answer a question with "what do you think it does?" or with silence, as the script says. Once you explain a mechanic, that tester can never test its discoverability.
- In the interview, ask what happened before you ask for opinions. Never lead. "Did you find the shop?" teaches that a shop exists.
- Record solutions that players propose as symptoms, not as designs. Testers know what they experienced. They are unreliable about the cause and the fix. The designer owns the fix.

### Questions From Lenses

Schell's lenses are sets of questions that examine a design from different perspectives ([*The Art of Game Design: A Book of Lenses*, 3rd ed.](https://www.routledge.com/The-Art-of-Game-Design-A-Book-of-Lenses-Third-Edition/Schell/p/book/9781138632059)). A lens gives a hypothesis, and a playtest checks it. An answer without a session is still a hypothesis.

- Choose lenses for the stage: loop and motivation for a core-loop prototype, curiosity and clarity for an onboarding build, challenge for a tuning build.
- Keep the list short enough that observers can watch for all of it. Carry an unanswered question to the next session.

### Turn Findings Into Changes

A playtest changes the design, a tuning value or a recorded decision, or it validates a hypothesis. If it does none of these, it was entertainment. The report keeps three layers apart:

1. **Observation:** what happened, verbatim from the log. Never edit it to fit a theory.
2. **Interpretation:** the suspected cause and competing explanations. A repeated observation establishes a pattern. Test the proposed explanation separately.
3. **Decision:** change, investigate further, or accept as intended. Each has an owner.

Classify findings in the report. This handbook uses **Blocker** for a failure that stops the test or invalidates a pillar, **Major** for a missed goal across participants, **Minor** for friction despite success and **Observation** for a signal that needs more evidence.

| Finding | Route to |
|---|---|
| Confused in the first minutes, missed mechanics, unread UI | [ux-and-onboarding.md](../disciplines/ux-and-onboarding.md) |
| Boring loop, no reason to continue, unclear goals | [core-loops.md](../foundations/core-loops.md), [mechanics-and-systems.md](../foundations/mechanics-and-systems.md), never juice |
| Difficulty spikes, dominant strategies, quit points at walls | [difficulty-and-balance.md](../disciplines/difficulty-and-balance.md) |
| Complaints about the pace of currency or rewards, hoarding, nothing to spend on | [economy-and-progression.md](../disciplines/economy-and-progression.md) |
| Lost in the space, backtracking, missed critical path | [level-design.md](../disciplines/level-design.md) |
| Controls feel bad, effects hide the state | [game-feel.md](../foundations/game-feel.md) |
| Story beats skipped or contradicted by play | [narrative-integration.md](../disciplines/narrative-integration.md) |

- A finding that would change a pillar or a recorded decision goes through a [DDR](../decisions/design-decision-records.md). Never patch it silently.
- Record isolated reactions as observations. Investigate a blocker immediately, even if only one tester encountered it.
- Do not redesign after every session. Collect findings, look for the pattern, and change one thing at a time, so that the next session can attribute the effect.

### Pair With Telemetry

Telemetry shows what players do, and playtests show why. [live-tuning-and-telemetry.md](../operations/live-tuning-and-telemetry.md) owns the instrumentation.

- For a recurring question, name a measure and owner. When telemetry is available, map the measure to an event. Otherwise tally it in the playtest report.
- Turn an anomaly into a playtest question. A drop-off at level 3 says what happens. The next session watches level 3 to find the reason.
- When sources disagree, compare builds, populations, observation conditions and measurement definitions before tuning.

## Common Mistakes And Forbidden Patterns

- Coaching a tester or counting a prompted discovery as an unaided success.
- A finding with no route and no owner.
- One observed session as evidence of what happens at scale.

## Verification And Proof

- Every moderated session has a script, a passed readiness check and a report that was filed within a day.
- The report separates observation, interpretation and decision. Each decision names an owner and a routed document.
- The roster shows which testers are spent, and all first-time findings trace to fresh testers.
- Each question traces to a lens, an open DDR or an earlier session. It has an answer, a follow-up session or an explicit carry-forward.
- Each stage gate names a session report as its evidence, not "it tested fine".
- Each design change since the last review cites the finding that motivated it.
- Recurring questions have an owner and a repeatable measure. Link the [telemetry definition](../operations/live-tuning-and-telemetry.md) where applicable.

Playtesting of a build is done when its stage-gate questions have answers with evidence, not when a session was held.
