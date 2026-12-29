# Multiplayer And Social Design

Design rules for fairness between players, matchmaking, asymmetric modes, cooperation, disruptive behavior and spectating. The [Godot multiplayer page](../../godot/systems/multiplayer.md) owns how state crosses the wire.

## Default Approach

Design and review each surface between players (matchmaking, chat, trading, collision, spectating) like a mechanic. It is one. Riot showed in League of Legends that a sentence on the loading screen measurably changes behavior ([Jeffrey Lin, "The Science Behind Shaping Player Behavior in Online Games", GDC 2013](https://gdcvault.com/play/1017940/The-Science-Behind-Shaping-Player)).

### Fairness In PvP

- [Sirlin's definition of fairness](difficulty-and-balance.md#viable-options-and-counterplay) is the acceptance test of each PvP mode. Sides can differ, but an unequal chance to win at equal skill is a defect. Do not plan to "fix it in tuning".
- Viable options, counterplay and the ban on hidden difficulty adjustment are in [difficulty-and-balance.md](difficulty-and-balance.md).

### Matchmaking

These defaults come from Josh Menke, ["Skill, Matchmaking, and Ranking Systems Design", GDC 2016](https://gdcvault.com/play/1023014/Skill-Matchmaking-and-Ranking-Systems) ([slides](https://archive.org/details/GDC2016Menke)).

- **A rating predicts.** Menke defines a skill system as "any method to measure player ability" that must "predict match outcomes correctly". If it predicts a 75% chance to win, that side wins about 75% of those matches, not 90%. A system that delivers 90% is a broken instrument, not a strict one. Validate the rating against real outcomes, not intuition.
- **Matchmaking serves retention, not the elegance of the rating.** "Hard to say what fun is, but we know what it isn't": a large skill gap. Minimize the gap inside a match.
- **Queue time against quality is a decision.** State "how long players should wait for a given drop in quality", and write the thresholds into a [DDR](../decisions/design-decision-records.md). Never let the load of the queue decide it.
- **The visible rank can differ from the rating, but openly.** Players notice "visually strange match-ups". Show the real skill balance of the match. Do not hide it.

### Asymmetric Modes

These defaults come from the postmortem of Dead by Daylight by Behaviour Interactive ([article](https://www.gamedeveloper.com/design/crafting-an-asymmetric-multiplayer-horror-experience-in-i-dead-by-daylight-i-), [GDC session](https://gdcvault.com/play/1025096/-Dead-by-Daylight-Object)).

- **Commit at concept time:** "either make both sides feel similar with only minor differences, or make two completely different games." Half-committed asymmetry has the problems of both.
- **Treat each side as its own experience for its own type of player,** with its own fantasy, loop, onboarding and playtest track. "Was the match fun?" hides the misery of one side in the average of the other.
- **Balance in small steps.** Introduce a mechanic on one side, level the field, repeat. There is no mirror to compare with. The target is an equal win rate at equal skill, not equal stats: "one of the hardest parts is trying to make each side feel fun without weakening them too much."

### Cooperation

- **The verbs that you ship are the behavior that you get.** The playtesters of Journey "just kept attacking each other and pushing each other into the pit", so thatgamecompany "removed the physics so they couldn't push each other into the pit" ([Siliconera](https://www.siliconera.com/journey-producer-reveals-how-gamer-reactions-influenced-the-game/)). Redesign verbs that let players harm each other (shoving, stealing, blocking). Do not ship them and moderate the result.
- **Design communication for each mode.** Riot made chat between teams opt-in and measured "a significant decrease in all measures of toxicity", with the same use of chat ([Game Developer](https://www.gamedeveloper.com/design/gdc-riot-experimentally-investigates-online-toxicity)). Start each channel restricted. Name the metric that justifies each extension.
- **Cooperation comes from designed verbs and channels, not from proximity.** [player-psychology.md](../foundations/player-psychology.md#the-three-needs) says when a mode earns the budget.

### Disruptive Behavior

- Classify conduct on the four axes of the Disruption and Harms in Online Gaming Framework: expression, delivery channel, impact, root cause (Fair Play Alliance and ADL Center for Technology and Society, 2020, [PDF](https://thrivingingames.org/wp-content/uploads/2020/12/FPA-Framework.pdf), [ADL page](https://www.adl.org/resources/report/disruption-and-harms-online-gaming-framework)). The alliance is now part of the [Thriving in Games Group](https://thrivingingames.org).
- Say "disruptive behavior", not "toxicity". The framework says that toxicity "fails to provide enough actionable information or useful feedback". The other term makes you name what is disrupted, how and why.
- Prevention through design beats moderation. The results of Riot and the change in Journey show that behavior is an output that you can tune.
- Each channel has block, mute and report from its first build. Where the game has voice chat, it also has text chat. [Ratings and accessibility law](ratings-and-compliance.md) depend on both.
- Each new channel between players (chat, voice, emotes, trading, body-blocking, invasions) passes the four axes at [design review](../checklists/design-review.md): what it can deliver, to whom and with what impact.

### Spectating

These rules come from a study of Dota 2, StarCraft 2, CS:GO and Hearthstone ([Carlsson & Pelling, Chalmers, Report 2015:129](https://publications.lib.chalmers.se/records/fulltext/224247/224247.pdf)).

- The spectator view is its own interface. Its most important parts are "at least discernible at all distances, screen sizes and at lower resolution streaming quality". Review it at stream resolution, not on a developer monitor.
- Give each team a color, and keep it the same in the world, the UI and the minimap. Pick colorblind-safe colors "from the start rather than implement a color blind mode later."
- Hide information until it matters. Prefer timely pop-ups to panels that are always on. Too much confuses the viewer, and too little strands them.
- A viewer who joins in the middle of a match can tell who leads from the score, round or resource indicators.
- Decide what spectators know that players do not. Showing everything destroys the tension.
- Interfaces often assume that the viewer has played the game. Each assumption that you drop widens the audience.

## Common Mistakes And Forbidden Patterns

- A communication channel that is added to a mode without a design review or a plan to measure it.
- A single "was it fun?" score for an asymmetric mode.

## Verification And Proof

- For each PvP mode, win rates at matched skill show that no start condition gives an advantage. The data comes from playtest tallies before launch and [telemetry](../operations/live-tuning-and-telemetry.md) after it. Each outlier has an open tuning task.
- Live data compares predicted win chances with outcomes. Drift starts a tuning task.
- The queue thresholds are in a DDR, and dashboards track queue time and skill gap against them.
- Each side of an asymmetric mode has its own playtest track, and the report reports the fun of each side separately.
- Each channel has a four-axes pass in the notes of a design review. It measures reports, mutes and usage, so that a change can be evaluated.
- The spectator view was reviewed at the target stream resolution. A fresh viewer who has not played the game says at a glance who is winning.
