# Prototyping

A prototype is the cheapest artifact that answers one design question. It does not start the codebase. You build it to throw it away.

## Default Approach

Write three lines before you build anything:

1. **The question,** phrased so that a playtest can answer it: "Is chaining dashes into attacks legible to a first-time player?"
2. **The pass and kill criteria:** which observed behavior counts as yes, no or inconclusive.
3. **The timebox:** a calendar deadline. Then you record the answer and stop the prototype, whatever its state.

### Paper First

Build a physical prototype before any digital one. Fullerton calls it the heart of the playcentric process ([prototyping chapter](https://www.taylorfrancis.com/chapters/mono/10.1201/9781003460268-9/prototyping-tracy-fullerton)):

- It is the fastest and cheapest method. A bad idea dies in hours, not weeks.
- Attention goes to gameplay, not to technology.
- Rules can change in the middle of a test.
- Each discipline can take part, and nobody waits for a programmer.

Sketch an economy question as a [flow diagram](../disciplines/economy-and-progression.md#model-before-you-build) first. Then write the paper rules. Skip paper only when it cannot represent the question, and note the skip in the written question.

### Fidelity Ladder

Enter at the lowest rung that can answer the question. Climb only when the answer of the current rung justifies the next investment. The names follow the [usual milestone terms](https://askagamedev.tumblr.com/post/77406994278/game-development-glossary-the-vertical-slice).

| Rung | Medium | Answers questions about | Typical cost |
|---|---|---|---|
| paper | cards, tokens, sketches, people who run the rules | rules, turn structure, economy flows, decision pressure, spatial layout | hours |
| digital greybox | placeholder art, one mechanic, hardcoded values | interaction with one system in real time, and simulations that are too large for paper | days |
| feel prototype | playable build with tuned input, camera and feedback | control, responsiveness, readability from moment to moment | days to weeks |
| first playable | core loop from start to end, placeholder content | whether the loop holds attention for a full session | weeks |
| vertical slice | one part of the game at the intended final quality | whether the team and pipeline can ship it | months |

- **Paper cannot answer a feel question.** [Feel](../foundations/game-feel.md) is control in real time. A question about control or juice enters at the feel rung, never below it and never above it.
- **The vertical slice is not a prototype.** It is an artifact for [production and funding](../operations/scoping-and-production.md#vertical-slice-policy). Do not build one to answer a design question.

### One Question Per Prototype

With two questions in one build, you cannot tell which answer was no.

- Give related questions separate prototypes. Order them by risk. Start with the question whose "no" kills the concept.
- The answer comes from observed play, not from the opinion of the team. The session follows [playtesting.md](playtesting.md) and passes [playtest readiness](../checklists/playtest-readiness.md).
- If the answer is inconclusive at the deadline, record "inconclusive" and a decision: rephrase the question, climb one rung, or kill the line of inquiry. Never extend the timebox silently.

### Throw It Away

A prototype has [throwaway quality by definition](https://askagamedev.tumblr.com/post/77406994278/game-development-glossary-the-vertical-slice). The usual failure is a prototype that tests well and quietly becomes the production codebase. The team then pays for a year for code that was written to be deleted.

- Keep the code outside the production mainline, in a separate repository or on a branch that is never merged.
- Build only what the question needs. Leave out polish, error handling, save systems and options menus.
- If the answer is yes, rebuild the mechanic under production standards. The prototype is the spec, not the seed. Record this in a [DDR](../decisions/design-decision-records.md) with the question, the build and the playtest result.
- To move prototype code into production instead, write a DDR that states why no rewrite is needed and which debt you accept.
- Delete the build, not the answer. Archive the question, the criteria, the findings and the decision. A killed question without a record is asked and built again next year.

## Common Mistakes And Forbidden Patterns

- A digital build for a question about rules or the economy that index cards would have answered by lunch.
- "Exploring the mechanic" without a written question. It produces a demo, not an answer.
- A jump from paper to first playable because the team is excited. It costs weeks to learn what days would have taught.

## Verification And Proof

- Each active prototype has a document with its question, criteria and timebox from before the build started.
- The question maps to exactly one rung, and the build is on that rung. The written question justifies each skipped rung.
- The answer came from a playtest with a [report](../templates/playtest-report.md).
- Each closed prototype has a recorded outcome: yes, no, or inconclusive with a decision. Dead ones are archived with their findings.
- No prototype code is reachable from the production mainline, or a DDR allows it.
- Each "yes" in production points at the rebuild commit or the DDR that waived it.

Prototyping is done when the riskiest questions of the concept have recorded answers, not when the prototype is fun to show.
