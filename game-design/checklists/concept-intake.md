# Concept Intake Checklist

Run this before any system design, loop diagram or prototype. The handbook says how to design. The concept must say what to build. An answer is concrete enough to design against: a written goal, a named platform, a number. "TBD" and "we'll see in production" are not answers.

## Resolve Each Box

Intake never stops the project. Use the first step that gives an answer:

1. Take the answer from the pitch or the brief.
2. Ask. Asking beats guessing. Ask all open questions once, in one batch, up front, and only those that change the design. Do not ask about a box that has a default below, unless the answer changes the shape of the game.
3. Take the default when the requester is not reachable or says "just make it", or when little depends on the box in a prototype. Record it as an assumption and continue.
4. Skip a section that does not apply to the shape. A weekend jam has no milestone ladder for funding.

Two decisions are irreversible: **single-player or multiplayer**, and **premium or live-service**. They change economy sinks, difficulty tuning, telemetry and the production plan. Ask about them whenever you can. If you cannot, take the default, write a [DDR](../decisions/design-decision-records.md), and state the assumption at the top of the one-pager, not in an appendix.

Never invent an answer that is not in the pitch, from the requester or in the table of defaults. Show each default on the concept one-pager, so that the requester can reject it cheaply.

## Sections By Shape

If the pitch does not show the shape, use "Premium release".

| Section | Jam or experiment | Premium release | Live-service |
|---|---|---|---|
| Experience Goals | yes | yes | yes |
| Audience And Constraints | only platform, input and accessibility | yes | yes |
| Scope Signals | only riskiest assumption and bounded scope | yes | yes, with the live rows |
| Open Questions | yes | yes | yes |

## Experience Goals

[design-pillars-and-vision.md](../foundations/design-pillars-and-vision.md) has the rules for goals and pillars.

- [ ] Two to four experience goals say what the player feels, decides or masters. They are not a list of features.
- [ ] A playtest with fresh players could refute each goal.
- [ ] Three to five pillars come from the goals. Each one can reject a feature. None is a genre label or a quality adjective.
- [ ] The aesthetic targets use the [MDA terms](../foundations/mechanics-and-systems.md#mda-vocabulary).
- [ ] The core loop fits in one sentence: a cycle of action and feedback, not a feature list. Only the hypothesis is needed now. The diagram comes with [design-a-core-loop.md](../recipes/design-a-core-loop.md).

## Audience And Constraints

- [ ] The audience is described by [motivations](../foundations/player-psychology.md) that it demonstrably has, not by demographics and not by motivations that the team hopes for.
- [ ] Two to four comparable titles are listed, with what their players expect and what this concept breaks on purpose. They are the cheapest calibration for audience, session shape and scope.
- [ ] The platforms and input methods are named. Input drives the work on control feel and onboarding.
- [ ] The session length and the place of play are stated. A commute session of ten minutes and a couch session of two hours need different loops and save models.
- [ ] The [minimum bar](../disciplines/accessibility.md#minimum-bar) of accessibility is committed now: remapping, text size, colorblind-safe signals, subtitles.
- [ ] The six questions in [ratings-and-compliance.md](../disciplines/ratings-and-compliance.md) are answered: age, regions and stores, communication, payment, data, and the owner of legal questions.
- [ ] Team size, budget ceiling and target date are written down. They limit the mix of loops and content.

## Scope Signals

- [ ] The concept is split into [loops and arcs](../foundations/core-loops.md#loops-and-arcs). Many arcs on a small team is a scope risk that intake must show.
- [ ] The riskiest assumption is named: the claim that kills the concept if it is false. A cheap paper or graybox [prototype](../quality/prototyping.md) can test it before any work at production quality.
- [ ] The [milestone ladder](../operations/scoping-and-production.md#milestone-ladder) is set: which rungs the project needs, and whether a vertical slice is needed for funding or skipped.
- [ ] Single-player or multiplayer is decided. Multiplayer brings fairness and viable options into scope from the first day.
- [ ] Premium or live-service is decided. Live-service brings economy planning, telemetry and remote tuning into scope at concept time.
- [ ] The first version is bounded in writing: what ships, and what explicitly does not. Scope creep during production is the default failure.

## Open Questions

Each box without an answer from the pitch is an open question. Send them in one message. Do not add questions one by one as design proceeds. A question that is still open when design starts takes the default.

### Defaults When The Pitch Is Silent

Anything that is not in this table has no silent default. It comes from the pitch or the requester. If the pitch has no experience goals, draft them from its strongest fantasy, put them at the top of the one-pager and invite a veto.

| Decision | Default | Record as |
|---|---|---|
| Comparable titles, team size, budget, target date | "unknown", with an owner, under Open risks. Then continue | one-pager |
| Audience | players of the comparable titles, with the motivations that those titles serve. Without titles, the motivations behind the experience goals | one-pager |
| Platform and input | the usual platform of the team. Without any signal, PC with full keyboard, mouse and gamepad support | one-pager |
| Session length | the median session shape of the comparable titles. Without titles, "unknown", as above | one-pager |
| Accessibility | the four items of the minimum bar, more tiers later | one-pager |
| Age, regions and stores | none. Ask, or list it as an open risk with an owner | one-pager |
| Single-player or multiplayer | single-player | DDR, and at the top of the one-pager |
| Premium or live-service | premium, complete at release, no live operation | DDR, and at the top of the one-pager |
| Milestone ladder | prototype and first playable always. A vertical slice only if external funding or a greenlight requires one | one-pager |
| First prototype | paper or graybox, against the riskiest assumption | one-pager |

"One-pager" means the assumptions table of the [concept one-pager](../templates/one-page-gdd.md).

## Proof

Design can start when:

- Each box that applies has an answer from the pitch, the requester or the table. Sections were skipped because of the shape, not because of convenience.
- The [concept one-pager](../recipes/write-a-one-page-gdd.md) has the goals, pillars, loop hypothesis, audience, constraints and assumptions.
- Both irreversible decisions have an answer from the requester, or a default with a DDR and a note at the top of the one-pager.
- The open questions were sent once, in one batch. The riskiest assumption has a named prototype that will test it.
- The first [design review](design-review.md) can cite this intake. It assumes that goals, pillars and a bounded scope exist.
