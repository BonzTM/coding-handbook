# Mechanics And Systems

This page owns the terms mechanics, dynamics and aesthetics, and the method that uses them. [frameworks-and-models.md](../decisions/frameworks-and-models.md) owns the choice of MDA, its critiques and the conditions for another framework.

## Default Approach

Specify each design at the three layers of MDA ([Hunicke, LeBlanc & Zubek, "MDA: A Formal Approach to Game Design and Game Research", 2004](https://users.cs.northwestern.edu/~hunicke/MDA.pdf)).

- **Start with the experience.** State the target aesthetics before you name a mechanic. The paper says that "thinking about the player encourages experience-driven (as opposed to feature-driven) design." A feature list without an intended experience is an incomplete spec. The targets come from the [pillars](design-pillars-and-vision.md).
- **Edit only mechanics.** Dynamics and aesthetics are outcomes. Each change names the rule, number or affordance that changes, the dynamic that it should shift, and the aesthetic that this serves.
- **Model the dynamics before you playtest them.** "By developing models that predict and describe gameplay dynamics, we can avoid some common design pitfalls." Use a cheap model before a build: a probability table, a spreadsheet or a flow diagram. The playtest checks the model. It does not replace it.
- **Use one meaning for each term.** Do not use "mechanic", "system" and "feature" as synonyms. Never fork the vocabulary in one spec. Another framework needs a [DDR](../decisions/design-decision-records.md).

### MDA Vocabulary

MDA breaks a game into rules, system and "fun", and gives each one a design counterpart:

| Layer | Definition in the paper | Control of the designer |
|---|---|---|
| Mechanics | "the particular components of the game, at the level of data representation and algorithms": the actions, behaviors and control mechanisms of the player, and the content | direct. This is the only layer that you write |
| Dynamics | "the run-time behavior of the mechanics acting on player inputs and each others' outputs over time" | indirect. It emerges in play |
| Aesthetics | "the desirable emotional responses evoked in the player, when she interacts with the game system" | indirect. It is the target, never the place to edit |

Designers and players read a game in opposite directions: "From the designer's perspective, the mechanics give rise to dynamic system behavior, which in turn leads to particular aesthetic experiences. From the player's perspective, aesthetics set the tone, which is born out in observable dynamics and eventually, operable mechanics." You build from the bottom up. The player experiences it from the top down.

Replace the word "fun" with the taxonomy of the paper, which "includes but is not limited to": sensation, fantasy, narrative, challenge, fellowship, discovery, expression, submission. A game pursues several of them in a stated order. In the example of the paper, Charades puts fellowship before challenge. Name the two or three that a feature serves. "Make it fun" is not a spec.

The taxonomy does not explain control feel or motivation. Use [game-feel.md](game-feel.md) and [player-psychology.md](player-psychology.md) for those. Do not stretch the MDA terms to cover them. Story needs more than the entry "narrative: game as drama". See [narrative-integration.md](../disciplines/narrative-integration.md).

### From Mechanics To Dynamics

- **Predict, then verify.** The Monopoly example of the paper is the method of this handbook. A probability model of two dice predicts the pace around the board. The feedback system ("as the leader or leaders become increasingly wealthy, they can penalize players with increasing effectiveness") predicts a runaway leader and the loss of "dramatic tension and agency."
- **Trace a complaint downward.** A complaint arrives as an aesthetic: "boring", "unfair", "grindy". Find the dynamic that produces it, then the mechanics that feed the dynamic. The fix is an edit of a mechanic. For Monopoly, the paper proposes subsidies for players who lag, or progressive taxes on leaders. It does not propose "make it more tense".
- **Use the known chains.** "Challenge is created by things like time pressure and opponent play." Fellowship "can be encouraged by sharing information across certain members of a session (a team) or supplying winning conditions that are more difficult to achieve alone." Expression "comes from dynamics that encourage individual users to leave their mark."
- **Name the feedback loop of each core system.** State whether it amplifies leads or corrects them, and whether that fits the target aesthetic. Accept a runaway loop only when you intend to shorten the game toward a climax.

### Interactions Between Systems

- Each new or changed mechanic declares its interaction surface: which mechanics it feeds, competes with or gates, and the dynamic that you expect from each pair. A mechanic that is reviewed in isolation is not reviewed.
- Before you implement mechanics that produce or consume resources, model them as an internal economy: pools, sources, drains, converters ([Adams & Dormans, *Game Mechanics: Advanced Game Design*, ch. 5](https://www.oreilly.com/library/view/game-mechanics-advanced/9780132946728/ch05.html)). See [economy-and-progression.md](../disciplines/economy-and-progression.md).
- When several options must stay viable against each other, prefer counter relationships to a ladder of power. See [difficulty-and-balance.md](../disciplines/difficulty-and-balance.md#viable-options-and-counterplay).
- Write a DDR for a mechanic change that touches a pillar, an economy invariant or the system of another team.

## Common Mistakes And Forbidden Patterns

- A spec at the wrong layer: "make it feel epic" or "increase tension", with no edit of a mechanic and no expected dynamic.
- Aesthetics understood as art direction or graphics polish. They are the emotional response that the systems produce.
- No declared interaction surface, so that the emergent dynamic is first seen in a live build.
- Several mechanics tuned in one change. Nobody can tell which one shifted the dynamic.
- A known runaway loop that stays because the mechanic "tests fine" in short sessions.

## Verification And Proof

- Each feature spec names its target aesthetics in priority order, the expected dynamics and the exact mechanics that change.
- Each system with resource flows or probability has a model from before the build. See the [balance spec](../templates/balance-spreadsheet-spec.md).
- Playtest findings have this form: aesthetic observation, inferred dynamic, candidate mechanic to change.
- Design reviews check the layer of each change and the interaction surface.
- A different framework has an accepted DDR before the spec merges.
