# Recipe: Design A Core Loop

Use this when a new concept, mode or major system needs its loop defined and proven before production. [core-loops.md](../foundations/core-loops.md) owns the rules.

## Files To Touch

- the experience goals and the loop diagram in the [one-pager](../templates/one-page-gdd.md)
- the map of skill atoms
- prototype materials at the lowest useful fidelity per [prototyping.md](../quality/prototyping.md)
- a [DDR](../decisions/design-decision-records.md), if the loop sets or changes a design invariant

## Steps

1. Write the [experience goals](../foundations/design-pillars-and-vision.md#experience-goals): what the player should feel and do in a session. Do this before you name any mechanic.
2. Name the loop as a sequence of actions that the player repeats.
3. Draw the moment loop and the session loop. Draw the meta loop only if the game has one. Otherwise write "no meta loop".
4. Break the moment loop into [skill atoms](../foundations/core-loops.md#skill-atoms). For each one, name the player action, the response of the simulation, the feedback and the skill that the player gains.
5. Classify each element as [loop or arc](../foundations/core-loops.md#loops-and-arcs). An arc that is labeled as a loop silently drains the budget for iteration.
6. Build a paper prototype of one full cycle. If paper cannot answer the question, document why and use the [lowest suitable fidelity](../quality/prototyping.md#fidelity-ladder).
7. Run the prototype test with at least one fresh player, following [run-a-playtest.md](run-a-playtest.md). Watch where they stall. A stalled skill atom marks the place where players get lost.
8. Decide to keep, revise or kill the loop against the experience goals. If you keep it and it sets an invariant, record that in a DDR.

## Invariants To Preserve

- Experience goals come before mechanics and outrank them.
- Each skill atom names a skill that the player learns. Cut an atom that teaches nothing, or classify it as an arc.
- The loop supports each design pillar. Otherwise a DDR resolves the conflict before production.
- The loop keeps teaching new patterns as skill grows.

## Proof

- a one-page loop diagram of the moment loop, the session loop and any meta loop that a reviewer understands without the author
- a map of skill atoms with no dead atoms and a named skill for each
- a completed prototype test where a fresh player repeated the loop three or more times unaided
- observed behavior that matches the experience goals, or the difference logged in the playtest report
