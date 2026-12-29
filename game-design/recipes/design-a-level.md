# Recipe: Design A Level

Use this for one level that teaches or stresses one mechanic, from the paper layout to a playable blockout. [level-design.md](../disciplines/level-design.md) owns the rules.

## Files To Touch

- the [one-page spec](../templates/one-page-gdd.md) of the level: the mechanic, its place on the difficulty curve and the four beats
- a layout on paper, attached to the spec as a photo or scan
- the blockout scene in the engine: untextured geometry only, no art assets
- the playtest [script and report](run-a-playtest.md) of the blockout
- the difficulty curve in the [balance workbook](../templates/balance-spreadsheet-spec.md), if this level shifts the curve

## Steps

1. Name the one [mechanic](../foundations/mechanics-and-systems.md) that the level introduces or develops, and its place on the difficulty curve. Write both into the spec before you sketch anything.
2. Sketch the level on paper as four labeled beats in order. Each beat is a separate region of the sketch. Note what the player must do in each.
3. Introduce: make failure cheap and the mechanic the only new thing on screen. Its own feedback teaches. No tutorial text.
4. Develop: design two or three configurations that get harder. Add a hazard, tighten the timing, or combine the mechanic with exactly one that the player already masters.
5. Twist: break the expectation of the develop beat. Invert the mechanic, put it in a new context, or let it collide with a system that the player has not seen it touch.
6. Prove: design a test without help that the player must pass to finish. It certifies only what this level taught.
7. Plan guidance without words. Light, geometry and landmarks mark the path. State the goal, never the solution. Give each cue a second channel.
8. Pass the [design review](../checklists/design-review.md). Then build the blockout from the sketch.
9. Run a [playtest](run-a-playtest.md) with fresh testers. Start no art pass until the blockout survives this test.

If the test shows a problem of the loop, go to [design-a-core-loop.md](design-a-core-loop.md). If it shows a problem of the curve, go to [tune-a-difficulty-curve.md](tune-a-difficulty-curve.md).

## Invariants To Preserve

- One new mechanic, four beats in order, no text, two channels for each cue, and no art before the blockout test. See [level-design.md](../disciplines/level-design.md#introduce-develop-twist-prove).

## Proof

- the spec, with the geometry of each beat
- the report of the blockout playtest
- the points of [Verification And Proof](../disciplines/level-design.md#verification-and-proof)
