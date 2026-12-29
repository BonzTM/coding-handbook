# Frameworks And Models

The default framework for each design concern, and the conditions for another one. The choice and its defense live only here. Topic pages apply the framework and cite its source.

## Default Approach

Use the framework with the strongest empirical or practitioner grounding for each concern. Treat it as shared vocabulary, not as dogma. Each departure needs a [DDR](design-decision-records.md). A model earns its place when it makes a decision checkable. If it changes no artifact, diagram or playtest question, do not adopt it.

### Approval Questions

Answer these in the DDR before you adopt a model that the table does not select:

1. Which decision does the default fail to support, concretely, in this project?
2. What is the evidence for the model: a peer-reviewed study, large-sample data, or the talk of one practitioner?
3. Is the model contested? Which critique applies to this use?
4. Which artifact does it produce (diagram, curve, spreadsheet, script), and which topic page owns that artifact?
5. Which playtest or telemetry result would reopen the choice?

### Default Choices

| Concern | Default | Alternative, and when | Avoid |
|---|---|---|---|
| [Analysis vocabulary](../foundations/mechanics-and-systems.md) | MDA | DDE, with a DDR, for experience-first or narrative-heavy work that exposes the gaps of MDA | a vocabulary for each project |
| [Loop analysis](../foundations/core-loops.md) | core-loop diagram, Cook's skill atoms, loops and arcs | a full map of skill atoms, when playtests show that players fail to master a specific skill. Content pacing, in a purely arc-driven narrative game | arcs priced as loops, diagrams that are specs |
| [Motivation](../foundations/player-psychology.md) | self-determination theory for design, Quantic Foundry profiles for audiences | none | Bartle types and quizzes derived from them |
| [Difficulty](../disciplines/difficulty-and-balance.md#difficulty-curve) | flow channel with visible options and self-selection | hidden adjustment, under the [policy](../disciplines/difficulty-and-balance.md#dynamic-difficulty-policy) | a single fixed curve without a point of self-selection |
| [Balance](../disciplines/difficulty-and-balance.md) | Schreiber's cost curves, counter relationships, Sirlin's tests of viable options and fairness | tuning from telemetry, when live data exists | tuning by feel without a cost model, a dominant option that ships knowingly |
| [Economy](../disciplines/economy-and-progression.md) | faucets and sinks in Machinations notation, Cook's value chains, a spreadsheet simulation | the machinations.io tool, with a DDR, when a live economy or one with several currencies outgrows diagrams and the spreadsheet | a currency without a sink audit, an economy balanced in code before it is modeled |
| [Pacing](../disciplines/economy-and-progression.md#progression-and-interest-curves) | Schell's interest curves | the [four steps](../disciplines/level-design.md#introduce-develop-twist-prove) inside a level that teaches a mechanic | pacing by the volume of content |
| [Game feel](../foundations/game-feel.md) | [Swink's definition](https://www.routledge.com/Game-Feel-A-Game-Designers-Guide-to-Virtual-Sensation/Swink/p/book/9780123743282), juice techniques of Nijman and of Jonasson & Purho | none | juice in place of a working core, effects that hide the state |
| [Playtests](../quality/playtesting.md) | Fullerton's playcentric protocol, fresh testers for onboarding | moderated sessions in a UX lab, when the budget allows it | a demo followed by questions, reused testers for first impressions |
| [Questions about a design](../quality/playtesting.md#questions-from-lenses) | Schell's lenses ask, playtests answer | none | a lens answer as evidence |
| [Documentation](../foundations/design-documentation.md) | Librande's one-page designs | heavier milestone documents, with a DDR, when a publisher contract requires it | a monolithic GDD, no documentation |
| [Accessibility](../disciplines/accessibility.md) | minimum bar and basic tier of the Game Accessibility Guidelines | APX patterns or Xbox guidelines, for a platform or a certification | a patch after release |
| [Telemetry](../operations/live-tuning-and-telemetry.md) | events for design questions, paired with playtests | A/B tests on segments, when the game is live | collecting everything, monetization designed from metrics |

### Contested Models

A contested model can be shared vocabulary. The page that applies it names the critique or links here. A position beyond these stances needs a DDR.

- **MDA** is criticized for neglecting narrative and audiovisual design, and it fits mechanics-first work better than experience-first work. DDE calls itself "an advancement of the MDA framework". The same paper says that MDA remains "the most widely accepted and practically employed approach to game design" ([Walk, Görlich & Barrett, "Design, Dynamics, Experience (DDE)", 2017](https://link.springer.com/chapter/10.1007/978-3-319-53088-8_3)). Treat no successor as settled. Learn from its critique.
- **Documentation:** no GDD is as wrong as a GDD of a thousand pages.
- **Telemetry** shows what players do, not why. Monetization driven by metrics is ethically contested. Quantitative data never overrides qualitative findings without a DDR that explains the conflict.
- The stances on [Bartle types](../foundations/player-psychology.md#motivation-profiles), [hidden adjustment](../disciplines/difficulty-and-balance.md#dynamic-difficulty-policy), [juice](../foundations/game-feel.md#juice-budget) and [vertical slices](../operations/scoping-and-production.md#vertical-slice-policy) are on their pages.

## Common Mistakes And Forbidden Patterns

- A framework that is adopted because it appeared in a talk, without written answers to the approval questions.
- A contested model that is presented as settled.

## Verification And Proof

- The DDR answers the approval questions. It names the critique of a contested model and addresses it for this use.
- The artifact of the model exists, and the DDR links it.
- A search of `foundations/`, `disciplines/`, `quality/` and `operations/` finds no topic page that selects a different framework or contradicts a stance.
