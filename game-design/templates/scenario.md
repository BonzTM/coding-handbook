<!-- Copy to design/scenarios/<slug>.md. Use one row per case. Link workbook values by revision and key. -->
# Scenario — `<NAME>`

- **Owner** `<NAME>` · **Last updated** `<DATE>` · **Sync trigger** `<RULE OR DATA CHANGE>`
- **Question and prediction** `<MECHANICAL RESULT EXPECTED FROM ONE CHANGE>`
- **Baseline / candidate** `<MODEL OR BUILD IDS, DATA REVISIONS, WORKBOOK KEY>`
- **Method** `<EXACT CHECKPOINTS OR SAMPLE PLAN WITH RANGE AND TOLERANCE>`
- **Limits** `<TURNS OR SESSIONS, RUN COUNT, TIMEOUT AND STOP CONDITION>`

## Cases

| Case | Starting state and random inputs | Ordered actions or policy | Measure, units and acceptance rule |
|---|---|---|---|
| Target | `<SETUP, SEEDS OR SNAPSHOT>` | `<STEPS OR POLICY VERSION>` | `<TARGET>` |
| Neighbor | `<SETUP>` | `<STEPS OR POLICY VERSION>` | `<WHAT MUST HOLD>` |

## Results

- **Reproduction** `<STEPS OR COMMAND, ENVIRONMENT, INPUT AND OUTPUT LINKS>`
- **Baseline repeat** `<MATCH OR OBSERVED VARIATION>`
- **Coverage** `<PLANNED AND COMPLETED RUNS, FAILURES, EXCLUSIONS WITH REASONS, CONFIRMATION CASES>`

| Case | Baseline | Candidate | First difference or spread | Verdict |
|---|---|---|---|---|
| Target | `<RESULT>` | `<RESULT>` | `<DETAIL>` | `<PASS / FAIL / INCONCLUSIVE>` |
| Neighbor | `<RESULT>` | `<RESULT>` | `<DETAIL>` | `<VERDICT>` |

- **Decision** `<KEEP / REVISE / REVERT, REASON AND OWNER>`
- **Regression** `<MINIMAL FAILING INPUT, EXPECTATION AND RETEST LINK OR NONE>`
- **Player question** `<AUDIENCE, OBSERVABLE BEHAVIOR AND PLAYTEST FINDING OR OPEN>`
