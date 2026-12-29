# AGENTS.md - Game Design Project Contract

Rules for an agent that designs or changes a game. Read this file for each task. Then read only what your routing row names.

## Fast Path

**New concept**

1. Run [concept-intake.md](checklists/concept-intake.md). It says which answers come from the pitch, which ones to ask for, and which defaults apply.
2. Write the concept one-pager. Then prove the core loop in a prototype.

**Change to a game**

1. Read the `AGENTS.md`, the pillars and the open decision records of the project.
2. Find the row in [Change Routing](#change-routing). Read the documents of the "Start Here" column before you change the design.
3. Use the defaults of this handbook, unless a design decision record (DDR) of the project documents an exception.
4. Prove the change with the narrowest meaningful playtest or simulation. Then check the [Verification](#verification) table.

## Source Of Truth

1. The instructions of the person that you work for.
2. The pillars, DDRs and rules of the project.
3. This handbook. A topic page adds detail to this file. It does not weaken it.

| Folder | Owns |
|---|---|
| `foundations/` | shared terms and models. The pillars decide which features stay |
| `disciplines/` | the rules of one domain. They never redefine a term of the foundations |
| `quality/` | how to prove. A discipline states what to prove |
| `operations/` | milestones, cuts and live changes. Design documents promise no schedule |
| `decisions/` | the choice of frameworks, and when a DDR is needed |
| `templates/` | the documents to fill in |

## Invariants

- **Pillars gate scope.** Each feature traces to a named pillar. If it serves none, cut it or change the pillars with a DDR.
- **Loop before content.** A playable prototype proves the core loop before anyone builds content on it. Loops are repeatable. Arcs are consumed once and are priced that way.
- **Playtest evidence over intuition.** A design claim needs observed behavior against a stated experience goal. Record what players did, then what they said.
- **One page for each system.** Dense, visual and living. No monolithic GDD.
- **Teach by playing.** Onboarding introduces mechanics in controlled play, with few words, spread over time.
- **No strictly dominant option.** Several options stay viable.
- **Each faucet has a sink.** No resource enters the economy without a drain and a modeled flow.
- **Juice amplifies, never masks.** Effects keep the game state readable and do not replace a weak core.
- **Accessibility at design time.** Each project ships remapping, text size, colorblind-safe signals and subtitles. Only a DDR drops one. The basic tier of the guidelines is adopted by default, and the adoption sheet names each skip with a reason.
- **Telemetry answers a question.** It shows what players do, and playtests show why. Always pair them.
- **Numbers live in the balance workbook,** each with its derivation.
- **Difficulty options are visible.** Hidden adjustment needs a DDR, and is never used in competitive modes.
- **One owner for each term.** The [glossary](glossary.md) names it.

## Change Routing

| Change Type | Start Here | Also Update | Verify Or Confirm |
|---|---|---|---|
| new concept or pitch | [concept-intake](checklists/concept-intake.md), [pillars](foundations/design-pillars-and-vision.md) | concept one-pager, open questions, assumptions | each box is answered, asked, or defaulted and disclosed before design work; pillars named |
| pillars, vision, target experience | [pillars](foundations/design-pillars-and-vision.md), [DDRs](decisions/design-decision-records.md) | one-page GDD, scope plan | DDR recorded; every active feature still maps to a pillar |
| core loop | [core-loops](foundations/core-loops.md), [recipe](recipes/design-a-core-loop.md) | mechanics list, economy hooks, one-page GDD, prototype backlog | loop diagram current, prototype fidelity justified, loop playtested in prototype before content is built on it |
| mechanic or system rule | [mechanics-and-systems](foundations/mechanics-and-systems.md), [core-loops](foundations/core-loops.md) | loop diagram, workbook, glossary, one-page GDD | a prototype answers the question of the mechanic; `checklists/design-review.md` passes |
| audience or motivation profile | [player-psychology](foundations/player-psychology.md) | pillars, onboarding plan, recruiting profile | each claim cites a model; playtest recruits match the profile |
| controls, camera, feedback, juice | [game-feel](foundations/game-feel.md) | accessibility options for intense effects, playtest script | a fresh tester does what they intend; the state stays readable with all effects on |
| GDD, one-pager, spec, design wiki | [design-documentation](foundations/design-documentation.md), [recipe](recipes/write-a-one-page-gdd.md), [template](templates/one-page-gdd.md) | owner, date, sync trigger, glossary, linked DDRs, superseded doc versions | one page per system; the team can act on it without the author |
| level, encounter, space | [level-design](disciplines/level-design.md), [recipe](recipes/design-a-level.md) | difficulty curve, narrative beats, playtest plan | four beats in order; testers navigate without prompting |
| story beat, dialogue, cutscene | [narrative-integration](disciplines/narrative-integration.md) | level documents, pillars | narrative serves the loop or is priced as an arc; beats survive a player who skips text |
| currency, resource, reward, progression | [economy](disciplines/economy-and-progression.md), [recipe](recipes/balance-an-economy.md), [workbook spec](templates/balance-spreadsheet-spec.md) | difficulty curve, simulation profiles, live parameters and telemetry where applicable | flows modeled and simulated before ship; no faucet without a sink |
| difficulty curve, tuning, balance | [difficulty-and-balance](disciplines/difficulty-and-balance.md), [recipe](recipes/tune-a-difficulty-curve.md) | workbook, affected levels, retest audience and scenarios, telemetry where applicable | cost-curve check; no strictly dominant option; a playtest confirms that challenge tracks skill |
| tutorial, onboarding, first session | [ux-and-onboarding](disciplines/ux-and-onboarding.md) | signs and feedback, text size, first level, `templates/playtest-script.md` | fresh testers complete onboarding unaided; few words |
| accessibility option or review | [accessibility](disciplines/accessibility.md) | remapping, subtitles and text, effect options, adoption sheet | minimum bar met, or a DDR for each dropped item; basic-tier skips have a reason |
| store release, audience under 13, chat, purchases, random rewards, data collection, strong flashes | [ratings-and-compliance](disciplines/ratings-and-compliance.md) | concept one-pager, DDR with the name of the person who answered, store questionnaire | each trigger has an answer from a qualified person, or is an open risk with an owner |
| design artifact that the engine reads: tuning numbers, input actions, text keys | [workbook spec](templates/balance-spreadsheet-spec.md), then the engine handbook, for Godot [resources-and-data](../godot/foundations/resources-and-data.md#numbers-from-the-balance-workbook) | generated data files | the generator reports no difference |
| PvP, matchmaking, social or spectator feature | [multiplayer-and-social](disciplines/multiplayer-and-social.md) | workbook, playtest plan for each side, telemetry, DDR for the queue policy | equal win rate at equal skill; rating validated against outcomes; each channel passes the four axes |
| prototype | [prototyping](quality/prototyping.md) | prototype backlog, disposal plan | one question per prototype; answer recorded; the build is thrown away |
| scenario, or comparison of balance revisions | [scenario testing](quality/simulation-and-scenario-testing.md), [recipe](recipes/run-a-balance-experiment.md), [template](templates/scenario.md) | input revisions, workbook, affected playtest questions | repeat baseline, check target and neighboring cases, link observed play for experience claims |
| playtest | [playtesting](quality/playtesting.md), [recipe](recipes/run-a-playtest.md), [readiness](checklists/playtest-readiness.md), [script](templates/playtest-script.md), [report](templates/playtest-report.md) | paired session ID, recruiting profile, session build, findings backlog | dry run before confirming recruits, readiness checklist green before play; report filed after |
| scope, milestone, vertical slice, cut | [scoping-and-production](operations/scoping-and-production.md) | pillars, prototype backlog, cut list, DDR for a cut system, loop or pillar | milestone ladder explicit (prototype, first playable, slice or documented alternative); each cut has a dated line or a DDR |
| live tuning, remote config, A/B test | [live-tuning-and-telemetry](operations/live-tuning-and-telemetry.md) | workbook, economy model, event schema, rollback plan | tested on a segment before global rollout; qualitative check scheduled |
| framework or model | [frameworks-and-models](decisions/frameworks-and-models.md) | glossary, pages that cite the model | chosen from the table, with its critiques; not argued elsewhere |
| design decision that is not obvious or hard to reverse | [DDRs](decisions/design-decision-records.md), [common process](../platform/process/decision-records.md), [template](templates/ddr-template.md) | pre-prototype assumptions and review triggers, superseded DDRs, pillars if scope shifted, README links | DDR with status, alternatives and consequences before the change lands |
| design review before build commitment | [design-review](checklists/design-review.md) | open DDRs, one-page GDD, workbook | each box has evidence that a reviewer can point at |
| change of design ownership | [design-handoff](checklists/design-handoff.md), [handoff](../platform/process/handoff.md) | pillars, open DDRs, playtest schedule, live tuning access | the new owner answers the questions unaided |
| glossary term, or a page of this handbook | [CONTRIBUTING](CONTRIBUTING.md), [glossary](glossary.md) | the index of the folder, this table | one definition with one owner; all links resolve |

## Verification

There is no compiler for design. The gate is evidence, and [playtesting.md](quality/playtesting.md) says what counts. Run the narrowest check first. Before a milestone or a handoff, run all of them.

| Goal | Check | Expectation |
|---|---|---|
| pillars | trace the change to a pillar | a named pillar, a cut, or a DDR |
| loop | the change against the loop diagram | the loop still closes, and new actions feed a feedback loop |
| balance | position on the cost curve | no strictly dominant option. Deviations are investigated or documented |
| economy | flow model and simulation | each faucet has a sink. A playtest confirms the simulation |
| onboarding | fresh-tester session | target players get through unaided, with a filed report |
| feel and polish | all effects on | a new observer can state the game state |
| accessibility | minimum bar and adoption sheet | met, or a DDR or reason for each gap |
| live change | rollback path | written before the rollout, with a qualitative follow-up scheduled |
| documents | one-pager and glossary | they match the design, with no orphan terms |
| decisions | `design/decisions/` | hard-to-reverse choices have a DDR with alternatives and consequences |

For repeatable comparisons, record the setup, inputs, limits and expected outcomes before changing a value.

## Working Rules

- Prefer small changes that a test can check to broad redesigns.
- Do not add a system because it feels richer. Fit the current loop, unless the task is a pillar change.
- A prototype does not become production content.
- Present no contested model as settled.
- If the playtest contradicts the design or the simulation diverges, fix the design or report it. Do not claim that the change is done. If you could not run the proving playtest, schedule it and say so.
- For the reasons behind a rule, read [maintainer-reference.md](maintainer-reference.md).
