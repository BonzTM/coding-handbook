# Signals And Decoupling

How nodes communicate. [scene-and-node-architecture.md](scene-and-node-architecture.md) owns the boundaries between scenes.

## Default Approach

### Choose The Mechanism

Stop at the first one that works. Each later one is harder to debug, so the earlier one must fail for a reason, not only need more typing.

| Mechanism | Use it when |
|---|---|
| 1. method call | a parent starts behavior in a node that it owns |
| 2. [signal](https://docs.godotengine.org/en/stable/getting_started/step_by_step/signals.html) | a node reports what happened: child to parent, or sibling to sibling through the parent |
| 3. [group](https://docs.godotengine.org/en/stable/tutorials/scripting/groups.html) | one sender reaches many receivers that share a role |
| 4. event bus | sender and receivers are in unrelated branches, and no common ancestor can connect them |

The short form is "call down, signal up". The phrase comes from the community ([GDQuest](https://www.gdquest.com/tutorial/godot/best-practices/signals/), [GameDev Artisan](https://gamedevartisan.com/tips/call-down-signal-up)). The pattern is the [official one](https://docs.godotengine.org/en/stable/tutorials/best_practices/scene_organization.html). A child does not know whether anyone listens. Siblings never talk directly: the parent connects the signal of one to a method that calls the other.

### Name And Declare

```gdscript
## Emitted after damage or healing is applied.
signal health_changed(old_value: int, new_value: int)
```

- Use the past tense: `door_opened`, not `open_door`. If the name is a command, the design needs a method call. Change the design, not the name.
- Give each parameter a type.
- Pass the values that a receiver needs. Do not pass a reference through which it calls back into the sender. A handler that calls the sender at once shows a wrong payload.
- A signal that crosses a scene boundary is a contract. Follow [add-a-signal-contract.md](../recipes/add-a-signal-contract.md).

### Connect

- Connect in the editor when both nodes are saved in the same scene. Keep the generated name `_on_<node>_<signal>`.
- Connect in code when a node is created at run time. An editor connection for such a node exists only in the scene where you made it, and never fires in the game.
- The node that owns the relation connects, normally the parent. A child never climbs the tree to connect itself.

```gdscript
func _spawn_enemy() -> void:
	var enemy: Enemy = ENEMY_SCENE.instantiate()
	enemy.died.connect(_on_enemy_died)
	add_child(enemy)
```

- Use `node.signal_name.connect(handler)`, not `connect("signal_name", ...)`. With a typed node, a wrong name does not compile, because the project makes [`unsafe_property_access`](gdscript-style-and-typing.md#warnings) an error. With the engine default, the line fails only when it runs.
- After you rename or move a node, check the editor connections. They break silently.

### Groups

- Name a group in snake_case, in one constant at the system that sends to it.
- The group and the method that it calls are one contract. Every member implements the method with the same signature. Document both at the constant.
- Add static members in the editor and created nodes with `add_to_group()` in `_ready()`.
- `call_group()` returns nothing, and it does not reach nodes outside the tree. To ask a question, iterate over `get_tree().get_nodes_in_group()`.
- One known receiver needs a call or a signal, not a group.

### Event Bus

An event bus is an autoload that contains only signals. It has the cost of [every global object](scene-and-node-architecture.md#autoloads), so these limits apply:

- **Only signals.** No state, method or node reference. A system with state gets its own autoload.
- **Only events between systems**, for example `player_died` for the interface, the audio and the save service. Never parent and child, or siblings.
- **One sender for each signal.** If any system can emit it, nobody can trace it.

## Common Mistakes And Forbidden Patterns

- A local event that goes through the bus because the bus was already there.
- A payload such as `changed(data)` that each receiver must check again.

## Verification And Proof

- A test asserts the emission and the payload of each contract signal.
- The Signals panel in the editor shows no broken connection after a node was renamed or moved.
- The script of the event bus contains only `signal` declarations and comments.
- RPCs, not signals, cross the [network](../systems/multiplayer.md).
