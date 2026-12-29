# Level Design

Rules for spaces that teach and exercise mechanics.

## Default Approach

- A level delivers mechanics. It is not scenery. Good level design is driven by mechanics ([Dan Taylor, "Ten Principles of Good Level Design", GDC 2013, part 1](https://www.gamedeveloper.com/design/ten-principles-of-good-level-design-part-1-)).
- Start from the [mechanic](../foundations/mechanics-and-systems.md) that the level teaches or stresses, never from a layout that looks for a purpose later.
- Prove the level as untextured geometry in a playtest before any art pass.
- The [one-page spec](../templates/one-page-gdd.md) names the mechanic that the level introduces or develops, and its place on the [difficulty curve](difficulty-and-balance.md#difficulty-curve).

[design-a-level.md](../recipes/design-a-level.md) has the steps.

### Principles

Use Dan Taylor's list as the vocabulary of reviews. These carry the most weight (the rest is in part 1 and [part 2](https://www.gamedeveloper.com/design/ten-principles-of-good-level-design-part-2-)):

- **Fun to navigate.** Players always know where to go next. Light, geometry and landmarks tell them, not map markers or text.
- **Driven by mechanics.** A level that would work equally well in a different game does not do its job.
- **Tells what, never how.** The level states the goal and leaves the solution to the player. A signpost to the solution deletes the learning moment, and [learning is the fun](../foundations/core-loops.md#fun-as-learning).
- **No reliance on words.** The space carries story and instruction.

### Introduce, Develop, Twist, Prove

The default for each level that teaches a mechanic is the four-step structure of Nintendo (kishōtenketsu), which Koichi Hayashida described for *Super Mario 3D World* ([Game Developer](https://www.gamedeveloper.com/design/the-secret-to-i-mario-i-level-design)):

1. **Introduce:** a safe space where failure is cheap and the mechanic is the only new thing on screen.
2. **Develop:** harder configurations: more hazards, tighter timing, or a combination with one mechanic that the player already masters.
3. **Twist:** break the expectation. Invert the mechanic, put it in a new context, or let it collide with a system that the player has not seen it touch.
4. **Prove:** a final test that the player must pass with the mechanic and without help.

- Introduce one new mechanic for each level. A second one needs a documented reason in the spec.
- Keep the order. A twist before the develop beat tests a skill that the player had no room to acquire.
- The prove beat certifies what this level taught. It is a check, not a difficulty spike.

### Guidance Without Words

Default to zero instructional text in a level.

- Light and contrast pull the eye to the intended path. Geometry frames the next objective in the default camera.
- Landmarks give a constant reference. Show the same landmark from several points, so that orientation survives detours ([Level Design Book](https://book.leveldesignbook.com)).
- A controlled first encounter replaces a tutorial popup. The player experiments, and the feedback of the mechanic teaches. See [ux-and-onboarding.md](ux-and-onboarding.md#onboarding-rules).
- No prop, effect or light makes the game state ambiguous.
- Give each light or audio cue a second channel. See [accessibility.md](accessibility.md).
- A level also tells story through its space. [narrative-integration.md](narrative-integration.md#environmental-storytelling) owns how beats map to spaces.

### Combat And Encounter Spaces

The vocabulary comes from the [Level Design Book](https://book.leveldesignbook.com/process/combat/balance), which its community maintains.

- Name cover with these terms in specs and reviews. Soft cover blocks sight but not projectiles. Hard cover blocks projectiles and usually sight. Half cover is waist-high. It exposes the head and torso of a standing figure and protects a crouching one. Full cover protects a standing figure entirely.
- Avoid repeated waist-high boxes. Build cover into the architecture, with varied shapes.
- A sightline is the uninterrupted line from the player camera to an important part of the level. Vary the length and number of sightlines in each area. Rounded corners widen sightlines. Sharp corners cut them.
- For PvE, err on too much cover, because it encourages creative routes. For PvP, err on too little, because players make their own cover through mechanics.
- Give a competitive map three to four chokepoints. No single position can defend all of them. The share of territory that a side holds (map control) is what you balance.
- Each part of a map is useful in some game state and weak in others. This is the [rule against dominant options](difficulty-and-balance.md#viable-options-and-counterplay) in space.
- Make an encounter harder with placement, sightlines, cover and timing before you raise stats. Stats are a [tuning decision](difficulty-and-balance.md).

## Common Mistakes And Forbidden Patterns

- A teaching level that ends without a prove beat.
- A location on a competitive map that is always the correct choice.

## Verification And Proof

- A fresh tester completes the blockout with no spoken or written instruction from the team.
- The spec names the mechanic and points at the geometry of each of the four beats. A beat without geometry is a finding.
- At each decision point, testers say where they think they should go next. A wrong answer is a failure of the guidance, not of the tester.
- For combat: the cover is classified, the sightlines were walked from the player camera, and an adversarial playtest found no dominant position.
- The [design review](../checklists/design-review.md) passed before the blockout is built. [Playtest readiness](../checklists/playtest-readiness.md) passed before the first external test.
