# Game Feel

Rules for control quality and for the budget of polish ("juice"). Feel amplifies a working core. It never replaces one.

## Default Approach

Game feel is "real-time control of virtual objects in a simulated space, with interactions emphasized by polish" ([Steve Swink, *Game Feel*, 2009](https://archive.org/details/gamefeelgamedesi0000swin)). First get the control right. Then add polish. Do not start feel work on a [loop](core-loops.md) that has not passed a gray-box playtest.

### Control Baseline

Particles do not fix bad control. Before any juice, the controlled object meets this baseline:

- It reacts visibly on the next frame that the simulation can produce. Measure the latency from input to response. Do not guess it.
- Acceleration, deceleration and turning are values that a designer chose, not defaults of the physics engine. Record the values and the reasons.
- Decide input buffering and grace windows against the [pillars](design-pillars-and-vision.md). Do not add them case by case.
- Review it with the criteria of Swink: an aesthetic sensation of control, the pleasure of learning and mastering a skill, an extension of the senses and identity, and a unique physical reality.

If the gray-box version is not satisfying to steer, stop. Fix the control before you spend the polish budget.

### Juice Budget

Juice is maximal feedback for minimal input: tweens, particles, screen shake, sound. Jonasson & Purho show it step by step on a plain Breakout clone (["Juice It or Lose It", GDC Europe 2012](https://gdcvault.com/play/1016487/Juice-It-or-Lose)). Nijman gets the same result from about 30 tiny tricks: bigger bullets, muzzle flash, screen shake, camera lerp and kick, hitstop, permanence (ejected shells, corpses), sound (["The Art of Screenshake", INDIGO 2013](https://www.youtube.com/watch?v=AJdEqssNZ-U)).

- Budget polish as many small tricks that you can reverse one by one, not as one expensive effect. Each trick has an owner and a switch, so that a playtest can isolate its contribution.
- Give each interaction polish time in proportion to how often the player does it. The verbs of the core loop come first. Rare interactions get what is left.
- Juice can mask weak mechanics (["Indies, resist the urge to 'juice it or lose it'"](https://www.gamedeveloper.com/design/video-indies-resist-the-urge-to-juice-it-or-lose-it-)). If a playtest says that the loop is boring, change the [loop](core-loops.md) or the [mechanics](mechanics-and-systems.md). The fix is never more juice.

### Readability Over Spectacle

The player can read the game state during each effect. Usability (signs and feedback, clarity, low cognitive load) is half of Hodent's UX model ([*The Gamer's Brain*, 2017](https://thegamersbrain.com)), and an effect that hides the state fails it.

- Screen shake, hitstop, flashes and particles never hide information that the player needs for the next input. If a tester misreads the state during an effect, make the effect smaller or move it.
- Effects with a meaning (damage direction, hit confirmation, resource change) rank above spectacle. When the two conflict, cut spectacle first.
- Shake, flashes and hitstop have intensity and toggle options. See [accessibility.md](../disciplines/accessibility.md). The [flash limit](../disciplines/ratings-and-compliance.md#photosensitivity) applies with every setting.
- Readability failures are a standing item in each playtest script.

### Feel Iteration

You cannot specify feel up front. Tune it in the cycle of prototype, playtest and revision.

1. Prove the core interaction gray-box, with the control baseline only.
2. Add one trick at a time from the budget, behind its switch.
3. Playtest with the trick on and off. Keep it only if observers see better feel or readability, not just "more happening".
4. Record the accepted tricks with their values, and the rejected tricks with the reason.
5. Repeat the readability check whenever effects stack. Tricks that pass alone can fail together.

Write a [DDR](../decisions/design-decision-records.md) for a change of the control contract: latency targets, forgiveness windows, camera behavior.

## Common Mistakes And Forbidden Patterns

- Feel values that exist only in a build, with no record of the choice.
- Polish spread evenly over all interactions.

## Verification And Proof

- The gray-box version of the core interaction had a recorded playtest verdict before the first polish item started.
- Each trick is in the budget list with an owner and a switch. The build plays and reads correctly with all switches off.
- A [playtest report](../templates/playtest-report.md) shows each accepted trick on and off, and at least one readability observation with stacked effects.
- The measured latency and the response curves are in the design record, not only in the build.
- The options for shake, flash and hitstop work as [accessibility.md](../disciplines/accessibility.md) requires.
- Each change of the control contract since the last review has a DDR.
