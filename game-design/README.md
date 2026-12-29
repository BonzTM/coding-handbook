# Game Design Handbook

The default way to design a new game, whatever its engine: what to decide, in which order, and how to prove a design before production is built on it. It is not a tutorial. Monetization and business models are out of scope.

## Start

| You want to | Go to |
|---|---|
| start a game from a concept | [checklists/concept-intake.md](checklists/concept-intake.md) |
| change a game | [AGENTS.md](AGENTS.md#change-routing) finds the right page |
| give the handbook to an agent | point it to [AGENTS.md](AGENTS.md) |
| copy a document | [templates/](templates/README.md) |
| take over a game | [checklists/design-handoff.md](checklists/design-handoff.md) |
| change the handbook | [CONTRIBUTING.md](CONTRIBUTING.md) |

An agent reads `AGENTS.md` and then two or three pages for a task. It does not read the handbook from start to end. There are no reference projects yet. Start from the templates.

## Order Of Work

1. Three to five [design pillars](foundations/design-pillars-and-vision.md#pillars-as-decision-filters), before mechanics work.
2. A diagram of the core loop, before any content.
3. Prototype and playtest, before a spec.
4. One page for each system, not a monolithic GDD.
5. A [DDR](decisions/design-decision-records.md) for each decision that binds future work.

## Defaults

| Concern | Default | Use something else when |
|---|---|---|
| Economy model | flow map and balance workbook with a spreadsheet simulation | the flows need the machinations.io tool |
| Balance | cost curves for transitive objects, counter relationships for the others | fairness between players does not matter, as in many single-player games |
| Difficulty | flow channel with visible options | players select the challenge inside the game |
| Level structure | introduce, develop, twist, prove | no teachable mechanic drives the level |
| Tutorial | taught in the game with few words | never a text manual at the start |
| Playtest | scripted session with a report | almost never. An unscripted session is exploration, not proof |
| Accessibility | minimum bar and basic tier of the Game Accessibility Guidelines | the audience justifies the higher tiers or APX patterns |
| Milestones | prototype, first playable, vertical slice, production | the slice wastes too much content. Then prototype broadly first, with a DDR |
| Live tuning | remote config, A/B tests on segments, retention by cohort | the game has no live service |

[frameworks-and-models.md](decisions/frameworks-and-models.md) has every concern, with the alternatives and the critiques.

## Reading Paths

For a person who wants to learn the approach.

| You design | Pages in this order |
|---|---|
| a new concept | [concept intake](checklists/concept-intake.md) → [pillars and vision](foundations/design-pillars-and-vision.md) → [concept one-pager](recipes/write-a-one-page-gdd.md) → [core loops](foundations/core-loops.md) → [mechanics and systems](foundations/mechanics-and-systems.md) |
| the core loop and moment-to-moment play | [core loops](foundations/core-loops.md) → [player psychology](foundations/player-psychology.md) → [game feel](foundations/game-feel.md) → [prototyping](quality/prototyping.md) → [playtesting](quality/playtesting.md) → [recipe](recipes/design-a-core-loop.md) |
| levels and content | [core loops](foundations/core-loops.md) → [level design](disciplines/level-design.md) → [narrative](disciplines/narrative-integration.md) → [difficulty](disciplines/difficulty-and-balance.md) → [level recipe](recipes/design-a-level.md) → [curve recipe](recipes/tune-a-difficulty-curve.md) |
| a systems or economy game | [mechanics and systems](foundations/mechanics-and-systems.md) → [economy](disciplines/economy-and-progression.md) → [balance](disciplines/difficulty-and-balance.md) → [workbook spec](templates/balance-spreadsheet-spec.md) → [recipe](recipes/balance-an-economy.md) |
| the first hour | [UX and onboarding](disciplines/ux-and-onboarding.md) → [player psychology](foundations/player-psychology.md) → [accessibility](disciplines/accessibility.md) → [playtest readiness](checklists/playtest-readiness.md) → [recipe](recipes/run-a-playtest.md) |
| a game with players against each other | [multiplayer and social](disciplines/multiplayer-and-social.md) → [balance](disciplines/difficulty-and-balance.md) |
| a live game | [live tuning](operations/live-tuning-and-telemetry.md) → [balance](disciplines/difficulty-and-balance.md) → [economy](disciplines/economy-and-progression.md) → [playtesting](quality/playtesting.md) |
| a pitch or production plan | [scoping](operations/scoping-and-production.md) → [documentation](foundations/design-documentation.md) → [one-page template](templates/one-page-gdd.md) → [design review](checklists/design-review.md) |

Every project also uses [playtesting](quality/playtesting.md), [DDRs](decisions/design-decision-records.md) and the [design review](checklists/design-review.md). A project that ships also follows [accessibility](disciplines/accessibility.md), [ratings and compliance](disciplines/ratings-and-compliance.md) and [scoping](operations/scoping-and-production.md).

## Map

- `foundations/`: pillars, core loops, mechanics, psychology, game feel, documentation
- `disciplines/`: levels, narrative, economy, difficulty, UX, accessibility, ratings, multiplayer
- `quality/`: [prototyping](quality/prototyping.md), [playtesting](quality/playtesting.md) and [simulation and scenario testing](quality/simulation-and-scenario-testing.md)
- `operations/`: milestones and cuts, live tuning
- `decisions/`, `checklists/`, `recipes/`, `templates/`: each has an index. To compare revisions under the same conditions, use [run-a-balance-experiment.md](recipes/run-a-balance-experiment.md) and [scenario.md](templates/scenario.md)
- [glossary.md](glossary.md), [maintainer-reference.md](maintainer-reference.md)
- [../platform/process/](../platform/README.md): the process that all handbooks share
