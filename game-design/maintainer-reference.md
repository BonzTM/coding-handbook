# Maintainer Reference

How a design project is built up, how a design moves from concept to live game, and how the parts of this handbook fit. Read [AGENTS.md](AGENTS.md) first. Read this page when a change crosses domains or when you want to change a rule. The sources are next to the rules on the topic pages.

## Design Files Of A Project

The design state is a small set of versioned files, not one large document. This layout is a convention of this handbook.

```text
game-repo/
  design/
    pillars.md              design pillars and experience goals
    game-one-pager.md       the game identity one-pager
    <system>-one-pager.md   one-page GDDs, one per system
    decisions/              design decision records (DDRs)
    playtests/              one script + one report per session
    scenarios/              repeatable comparisons and regression cases
    balance/                balance spreadsheet specs and exports
  data/                     engine data files, generated from balance/
```

[templates/README.md](templates/README.md) maps each template to its destination.

## Lifecycle

1. **Concept intake:** pillars, experience goals and a one-page concept. Gate: [concept-intake.md](checklists/concept-intake.md).
2. **Prototype** the core loop at the cheapest fidelity that answers one named question. Start on paper. See [prototyping.md](quality/prototyping.md).
3. **Playtest** against the experience goals and revise, until the loop works or the concept is killed. See [playtesting.md](quality/playtesting.md).
4. **Prove the first playable.** Use a vertical slice for funding or pipeline risk. Document an alternative in a DDR per [scoping-and-production.md](operations/scoping-and-production.md).
5. **Production:** build content against proven systems. Gate: [design-review.md](checklists/design-review.md). Decisions that are hard to reverse get a [DDR](decisions/design-decision-records.md).
6. **Launch and live tuning:** pair telemetry with playtests. Values change through data, not through client patches. See [live-tuning-and-telemetry.md](operations/live-tuning-and-telemetry.md).

Steps 2 and 3 are a loop, not a phase. A design that skips them is untested.

## Which Proof Answers Which Question

The wrong kind of proof does not answer the question.

| Proof | Default stage | What it proves |
|---|---|---|
| paper prototype | concept | the loop can work and the rules are clear, at almost no cost |
| digital prototype | before production | feel and control in real time, which paper cannot carry |
| Kleenex test (fresh tester, used once) | onboarding and tutorial | comprehension at first contact |
| structured playtest | each iteration | observed behavior against written experience goals |
| spreadsheet or Machinations simulation | balance and economy | resource flows and cost curves, before content is built |
| [repeatable scenario](templates/scenario.md) | [balance experiments](recipes/run-a-balance-experiment.md) and regressions | what changed under specified inputs and what stayed intact |
| vertical slice | funding gate | all major systems together at the intended final quality |
| telemetry and A/B cohort | live | what players do at scale, never why |

## How The Parts Fit

[AGENTS.md](AGENTS.md#source-of-truth) says what each folder owns. An agent reads that file for each task, and this page only when it needs a reason. These borders between pages are easy to confuse:

| Page | Owns | Does not own |
|---|---|---|
| [design-pillars-and-vision.md](foundations/design-pillars-and-vision.md) | pillars, goals, the veto test for features | feature lists, milestones, the order of cuts |
| [core-loops.md](foundations/core-loops.md) | loop diagrams, skill atoms, loops and arcs | economy numbers, level layouts |
| [mechanics-and-systems.md](foundations/mechanics-and-systems.md) | mechanic specs, interaction rules, MDA terms | narrative content, pacing of a level |
| [player-psychology.md](foundations/player-psychology.md) | motivation models and when to apply them | difficulty numbers, monetization |
| [game-feel.md](foundations/game-feel.md) | feel, juice, readability | the choice of core mechanics |
| [design-documentation.md](foundations/design-documentation.md) | document formats and their life | the decisions that the documents record |
| [level-design.md](disciplines/level-design.md) | level structure, guidance without words | story, balance of systems |
| [narrative-integration.md](disciplines/narrative-integration.md) | fit of story and mechanics, arc content | loop design, level metrics |
| [economy-and-progression.md](disciplines/economy-and-progression.md) | faucets and sinks, value chains, simulation | live pricing experiments |
| [difficulty-and-balance.md](disciplines/difficulty-and-balance.md) | cost curves, viable options, shape of the curve | the telemetry pipeline |
| [ux-and-onboarding.md](disciplines/ux-and-onboarding.md) | usability, cognitive load, tutorials | accessibility tiers and minimum |
| [accessibility.md](disciplines/accessibility.md) | minimum bar, tiers, adoption sheet | general usability |
| [ratings-and-compliance.md](disciplines/ratings-and-compliance.md) | questions about ratings, privacy and law, the photosensitivity limit | answers to legal questions |
| [multiplayer-and-social.md](disciplines/multiplayer-and-social.md) | fairness in PvP, matchmaking, disruptive behavior, spectating | netcode, competitive balance rules, motivation models |
| [prototyping.md](quality/prototyping.md) | fidelity ladder, one question per prototype | funding milestones, playtest protocol |
| [playtesting.md](quality/playtesting.md) | session protocol, recruiting, observation | telemetry, building prototypes |
| [simulation-and-scenario-testing.md](quality/simulation-and-scenario-testing.md) | controlled comparisons, replay inputs and limits | player experience verdicts, engine tooling |
| [scoping-and-production.md](operations/scoping-and-production.md) | milestones, vertical slice, cuts | the design of any system |
| [live-tuning-and-telemetry.md](operations/live-tuning-and-telemetry.md) | remote config, experiments, cohort metrics | first balance, playtest protocol |

## Typical Failures

| Symptom | Likely cause | First fix |
|---|---|---|
| the feature list grows, but the game is not fun | no proven core loop | cut to the loop, prototype and playtest it: [design-a-core-loop.md](recipes/design-a-core-loop.md) |
| playtests keep returning "it was fine" | questions instead of observation, friends and teammates as testers | scripted sessions, fresh testers, observed behavior: [run-a-playtest.md](recipes/run-a-playtest.md) |
| one strategy dominates | a strictly dominant option, or benefits that grow faster than costs | audit the cost curve and add counters: [difficulty-and-balance.md](disciplines/difficulty-and-balance.md) |
| a live currency becomes worthless | faucets outrun sinks | model the flows, add or widen sinks: [balance-an-economy.md](recipes/balance-an-economy.md) |
| players quit in the first session | much text at the start | teach in play and spread the mechanics: [ux-and-onboarding.md](disciplines/ux-and-onboarding.md) |
| more polish, less clarity | juice that masks a weak or unreadable core | check readability before you add effects: [game-feel.md](foundations/game-feel.md) |
| the GDD exists, and nobody reads it | one large document | one visual page for each system: [write-a-one-page-gdd.md](recipes/write-a-one-page-gdd.md) |
| telemetry says what changed, and the team guesses why | numbers without sessions | run playtests on the question that the metric raised |
