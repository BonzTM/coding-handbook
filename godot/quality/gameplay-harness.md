# Gameplay Harness

Run a repeatable gameplay scenario through the same rules as the player, with evidence that identifies where two runs diverge.

## Default Approach

Start with a single fixture in the [existing test suite](testing.md). Add command replay when reconstructing a failure costs more than saving the inputs. Add snapshots when replaying from the beginning becomes expensive. Keep these tools in tests or development builds. This is an optional technique for Godot 4.x projects with recurring [scenario comparisons](../../game-design/quality/simulation-and-scenario-testing.md).

### Exercise The Real Rules

- Translate [InputMap actions](../foundations/input-handling.md) into typed requests at the scene boundary. Have the replay driver submit the same requests. The simulation validates them, owns state and returns outcomes for presentation. Test actual input bindings separately.
- Keep rules that need no scene in plain typed objects. Use the existing integration suite for scene wiring and physics. See Kyle Kukshtel, “Addressable State” and “Standalone Simulation” in [Your Game Is A Harness](https://kylekukshtel.com/ai-harness-engineering-game-development-claude-code).
- Supply validated, versioned [designer data](../foundations/resources-and-data.md) at setup. Start each case with fresh mutable state. Never modify a shared resource to tune the next case.
- Record command schema, tick or turn, sequence within that step, stable actor ID, action and typed arguments. Assert acceptance or the expected rejection. Stop on an unexpected result and report the step and differing fields.

### Restore A Known Position

- Pin the build, engine, data revision, tick settings and snapshot schema. Include pending actions, timers, entity IDs, the next command index and the state needed to resume each random stream.
- Give independent systems their own seeded [RandomNumberGenerator](https://docs.godotengine.org/en/stable/classes/class_randomnumbergenerator.html). Keep cosmetic draws separate from gameplay. Restore the seed first, then the captured `state`. Godot calls the algorithm “an implementation detail”. Recheck replay compatibility on upgrades.
- For [JSON](https://docs.godotengine.org/en/stable/classes/class_json.html), encode full-width integer IDs and random state as decimal strings. Validate type, syntax and range on input. Test exact round trips with values above the consecutive integer range of a double.
- Follow the [save boundary](../systems/save-and-load.md) for persisted data. Use synthetic fixtures and isolated test storage. Reject unsupported versions, unknown actions, invalid references and oversized inputs before applying changes. Never load user-supplied resources or dispatch arbitrary method names from a replay.

### Match The Check To The System

| Question | Run | Evidence |
|---|---|---|
| Did the rule change? | Run the fixture [headless](https://docs.godotengine.org/en/stable/tutorials/editor/command_line_tutorial.html) with a step limit and runner timeout. | Compare ordered events and named state fields at each checkpoint. |
| Does a physical interaction still work? | Advance physics ticks under the same settings. | Check the outcome and declared tolerances. Godot says “Physics in Godot, regardless of physics engine, is not deterministic” ([Physics introduction](https://docs.godotengine.org/en/stable/tutorials/physics/physics_introduction.html)). |
| Did the interface change? | Use a separate rendered run. Fix renderer, viewport, camera, language, scale and animation position. Wait for [RenderingServer.frame_post_draw](https://docs.godotengine.org/en/stable/classes/class_viewport.html) before reading the viewport texture. | Save baseline, candidate and the difference in the region under test. Record masks and tolerance. Review the whole frame before accepting a new baseline. |
| Did cost change? | Repeat the same workload after warm-up on the same hardware and build type. | Write a bounded CSV or JSON summary with case, revision, samples, units and spread. Verify [monitor availability](https://docs.godotengine.org/en/stable/classes/class_performance.html) first. Some debug monitors return zero in release. Keep the [profiler captures](../operations/performance-and-profiling.md). |

## Common Mistakes And Forbidden Patterns

- Testing a second implementation of the rules or setting the expected end state directly.
- Restoring only the initial seed partway through a run.
- Treating a timeout, missing image or unavailable monitor as a successful comparison.
- Updating expected output automatically after a mismatch.

## Verification And Proof

- Replay from the start and resume from a midpoint. Compare the remaining checkpoints. For the [harvest example](../../game-design/recipes/run-a-balance-experiment.md), restore after turn two and check both the first affordable turn and the final total on each path. [test_harvest_scenario.gd](../reference/examplegame/test/unit/harvest/test_harvest_scenario.gd) does this in the gate.
- Add an extra cosmetic draw. Confirm that the gameplay outcomes stay unchanged.
- Reject an invalid command and an incompatible snapshot without mutating live state. Verify that a deliberately wrong expectation fails the test at the right step.
- Attach the reproduction command, input revisions and result to the scenario. Run the [normal verification gate](../AGENTS.md#baseline-verification) for project changes.
