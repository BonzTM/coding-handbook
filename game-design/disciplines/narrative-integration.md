# Narrative Integration

Rules for the cost of story content, for story and mechanics that say the same thing, and for story told through space. Narrative serves the [pillars](../foundations/design-pillars-and-vision.md). It is not a parallel product.

## Default Approach

Story attaches to the [core loop](../foundations/core-loops.md), which is the fixed point. When the two conflict, the loop wins. To override that, write a [DDR](../decisions/design-decision-records.md).

### Budget Loops And Arcs

- Classify each narrative deliverable as [loop or arc](../foundations/core-loops.md#loops-and-arcs) before it enters the schedule. It is a statement about cost, not about style. Arc content is spent once for each player. Loop content pays back in every session.
- Set an explicit cap for arc content. Custom scenes, set pieces that play once and branches are a question of [scope](../operations/scoping-and-production.md), not of tone.
- Prefer devices that attach to loops: reactive barks, consequences in the systems, and environments that mean something new on replay. A story beat that the player revisits is loop content. A beat that the player consumes once and then skips is an arc.
- Each branch adds its full cost, but a player sees one path. Default to branches that join again or that recolor loop content. Full exclusive branches need a DDR.

### Mechanics And Story Agree

In ludonarrative dissonance, the gameplay and the non-interactive story assert opposing themes. Clint Hocking coined the term for BioShock in "Ludonarrative Dissonance in Bioshock" (October 2007, `clicknothing.typepad.com`, now offline, [summary](https://en.wikipedia.org/wiki/Ludonarrative_dissonance)). The game "promotes the theme of self-interest through its gameplay while promoting the opposing theme of selflessness through its narrative."

- Audit the incentives, not the script. For each mechanic, state what the rewards teach the player to value. Compare that with what the story claims to value. Players experience [aesthetics first](../foundations/mechanics-and-systems.md#mda-vocabulary), so they perceive a dissonant incentive as if the game lies, whatever the script says.
- Resolve a contradiction in the rewards or in the story. Never cover it with dialogue.
- A mechanic change that inverts an incentive also changes the narrative. Each [design review](../checklists/design-review.md) checks this.

### Environmental Storytelling

- Use the space before the script. In Don Carson's theme-park principle, "the story element is infused into the physical space," with staged areas of cause and effect "that lead the game player to come to their own conclusions about a previous event" ([2000](https://www.gamedeveloper.com/design/environmental-storytelling-creating-immersive-3d-worlds-using-lessons-learned-from-the-theme-park-industry)).
- Build spaces that the player interprets, not spaces that recite. Worch and Smith describe information that the player pulls "in opposition to traditional fictional exposition", from spaces with "an inherent sense of history" that "invite the player's mind to piece together implied events" ([GDC 2010](https://gdcvault.com/play/1012647/What-Happened-Here-Environmental)). The means are props, scripted events, textures, light and composition, and systems that react to the player.
- Narrative supplies the implied event. Level design stages it. A level that needs words to tell its story fails [Taylor's principles](level-design.md#principles).
- Deliver a beat with the first of these that works, from cheapest and strongest to most expensive: readable space, reaction of a system, incidental dialogue, cutscene. Go one step down only when the step above is insufficient, not merely unwritten.
- A staged scene that players cannot decode in a [playtest](../quality/playtesting.md) is a bug, not a subtlety.

### Dialogue And Cutscenes

- Use as few words as possible. Show before you tell. George Fan's rule for tutorials also applies to story ([GDC 2012](https://gdcvault.com/play/1015541/How-I-Got-My-Mom)).
- A cutscene is the most expensive and least interactive arc content. Record a justification for each: the beat that space, systems and incidental dialogue cannot deliver. No justification, no scene.
- Each cutscene can be skipped, and each line has a subtitle. See [accessibility.md](accessibility.md).
- Place beats on an [interest curve](economy-and-progression.md#progression-and-interest-curves): a hook, peaks with rest between them, a climax. Story beats and the loop compete for the same attention. Schedule beats against the rhythm of the loop, not against that of a screenplay.
- Write beat sheets and one-pagers, not a story bible that nobody reads.

## Common Mistakes And Forbidden Patterns

- A story bible before a core loop exists. The loop will change, so the content is written twice.
- A known contradiction between incentive and theme that ships as "tone". It is a design defect with an owner.
- Exposition in unprompted dialogue, scrolling text or codex entries where a space should carry the story.
- A cutscene that holds information critical to progress, with no backup in the world for players who skip it.
- A late veto of a loop or balance change because "the story requires it". The pillars settle that conflict, not seniority.

## Verification And Proof

- Each narrative deliverable in the schedule is labeled loop or arc, and the scope sheet shows the arc totals.
- A table lists each mechanic, what its rewards teach and what the story claims, with zero unresolved contradictions at design review.
- For each staged scene, fresh playtesters say "what happened here" without a prompt. A scene that most testers cannot reconstruct goes back to layout.
- A ledger lists for each cutscene its justification, its skip path and its subtitle coverage.
- The count of words in each beat goes down over the iterations.
