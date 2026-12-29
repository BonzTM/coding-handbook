# Ratings And Compliance

Which design choices touch age ratings, privacy and accessibility law, and which questions to ask before you commit to them.

> **Warning:** this page is not legal advice, and rules change. It tells you when to ask. A qualified person answers.

## Default Approach

Ask these questions at [concept intake](../checklists/concept-intake.md). Record the answers in the concept one-pager. Ask again when a trigger below enters the design.

1. How old is the youngest player that the game targets or attracts?
2. In which countries does it ship, and in which stores?
3. Can players talk, trade or share content?
4. Can players pay after the purchase? Is any paid result random?
5. What does the game send from the player's device, and to whom?
6. Who in the project owns ratings and legal questions?

If nobody can answer question 6, that is the first open risk of the project.

### Triggers

| The design adds | Ask | Official source |
|---|---|---|
| any store release | Which rating does each store and country need? Who fills in the questionnaire? | [IARC](https://www.globalratings.com/), [ESRB](https://www.esrb.org/ratings/ratings-process/), [PEGI](https://pegi.info/what-do-the-labels-mean), [Steam content survey](https://partner.steamgames.com/doc/gettingstarted/contentsurvey) |
| paid random items | Is the higher rating acceptable? Which countries limit them? Must the game show the odds? | [PEGI](https://pegi.info/what-do-the-labels-mean), [Apple guideline 3.1.1](https://developer.apple.com/app-store/review/guidelines/), [Google Play payments](https://support.google.com/googleplay/android-developer/answer/9858738) |
| limited-time offers, daily rewards, streaks | Does the rating change? Does the player lose something by staying away? | [PEGI](https://pegi.info/what-do-the-labels-mean) |
| voice chat, text chat or user content | Can a player block, mute and report? Who moderates? Is the chat accessible? | [PEGI](https://pegi.info/what-do-the-labels-mean), [FCC on game communication](https://www.fcc.gov/consumers/guides/accessibility-communications-video-games), [European Accessibility Act](https://eur-lex.europa.eu/eli/dir/2019/882/oj) |
| players under 13, or a style that attracts them | Which data may the game collect, and who consents? | [US COPPA rule](https://www.federalregister.gov/documents/2025/04/22/2025-05904/childrens-online-privacy-protection-rule) |
| telemetry, crash reports, accounts or advertising | What is the legal basis? How does a player see and delete the data? | [European Commission on data protection](https://commission.europa.eu/law/law-topic/data-protection_en) |
| purchases inside a web or mobile game | Does the purchase flow have accessibility duties? | [European Accessibility Act](https://eur-lex.europa.eu/eli/dir/2019/882/oj) |
| sale to consumers in the EU | Which product safety duties apply, including health risks? | [General Product Safety Regulation](https://eur-lex.europa.eu/eli/reg/2023/988/oj) |
| content made by generative AI | Which stores need a disclosure? | [Steam content survey](https://partner.steamgames.com/doc/gettingstarted/contentsurvey) |

PEGI changed its criteria in June 2026. Paid random items now give a rating of 16 or 18, limited-time offers 7 or 12, and rewards for returning 7 or 12. Chat with no way to block or mute, and no moderation, gives 18. Read the linked page before you rely on these numbers.

### Photosensitivity

> **Warning:** this is a safety limit, not an option. It applies with every setting.

- Nothing flashes more than three times in one second, unless the flash is below the general and red flash thresholds of [WCAG 2.3.1](https://www.w3.org/WAI/WCAG22/Understanding/three-flashes-or-below-threshold.html).
- Check full-screen flashes, saturated red, lightning, strobes and high-contrast stripes first.
- Record the strongest effects of each milestone build. Check the video with an analysis tool that the WCAG page names.
- Keep a seizure warning and a setting for reduced flashing. Neither one replaces the limit.

### Store Accessibility Tags

The [Accessible Games Initiative](https://accessiblegames.com/) defines tags that stores can show on a product page. Map the adoption sheet of [accessibility.md](accessibility.md) to these tags before the store page goes live. Claim a tag only when a test proved the feature.

## Common Mistakes And Forbidden Patterns

- A rating questionnaire filled in from memory in release week.
- Chat designed first and moderation planned later.
- A paid random item that enters the economy as one more faucet.
- A legal conclusion written by a designer or an agent. Write the question and the owner instead.

## Verification And Proof

- The concept one-pager answers the six questions or lists them as open risks with an owner.
- Each trigger in the design has a decision record that names who answered and when.
- The answers in the rating questionnaire match the shipped build.
- The milestone review links the analysis report for flashes.
