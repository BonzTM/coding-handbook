# Animation

Each animated property has exactly one owner. Two writers of one property give the last writer's value, and nobody notices.

## Default Approach

### Choose The Owner

| Tool | Use it when | Never |
|---|---|---|
| [`AnimationPlayer`](https://docs.godotengine.org/en/stable/tutorials/animation/introduction.html) | the values are known and edited as keyframes | for blending or state logic. It has only a fixed cross-fade |
| [`AnimationTree`](https://docs.godotengine.org/en/stable/tutorials/animation/animation_tree.html) | clips are blended or ordered by game state. It plays the clips of an `AnimationPlayer` | together with `play()` on that player |
| [`Tween`](https://docs.godotengine.org/en/stable/classes/class_tween.html) | the target value is known only at run time, for example a camera zoom | for animation that somebody edits |
| `_physics_process()` | the motion moves a physics body in the game | replaced by keyframes. Animation decorates this motion |

### Tweens

- Create a Tween with `create_tween()` at the moment it should start. `Tween.new()` gives an invalid one. Do not create one in each frame.
- Do not reuse a finished Tween. Its behavior is undefined.
- Kill the running Tween before you start another one on the same property. Otherwise "the last one created will take priority".
- A Tween that a node created stops when the node is freed.

### State Machines

- While an `AnimationTree` is active, ["playback and transitions should be handled using only the AnimationTree"](https://docs.godotengine.org/en/stable/classes/class_animationtree.html).
- Change the state with `travel()` on `animation_tree["parameters/playback"]`. It finds a path through the graph and visits each state on the way. An extra transition can therefore add an unwanted state. Keep only the transitions that you need.
- Choose the switch mode: *Immediate* now, *Sync* now at the same playback position (walk to run), *At End* after the current clip (attack to idle).
- Decide in the script. Use `travel()` or a boolean condition, not an advance expression. An expression is game logic in a resource, where no test or search finds it.
- Blend locomotion with `BlendSpace1D` or `BlendSpace2D`. Take the blend position from the velocity of the physics code.

### Movement From Animation

- Bodies move by [code in the physics tick](physics-and-movement.md). An animation moves a colliding object only when that is an `AnimatableBody2D` or `AnimatableBody3D`.
- For root motion, set `root_motion_track`. The clip then [stays in place](https://docs.godotengine.org/en/stable/classes/class_animationmixer.html). Read `get_root_motion_position()` and `get_root_motion_rotation()` in each tick, and give the motion to `move_and_slide()`. Divide the position by `delta` first, because `move_and_slide()` multiplies by it again.
- If the character turns, also apply the rotation accumulator, as the [guide](https://docs.godotengine.org/en/stable/tutorials/animation/animation_tree.html#root-motion) shows.

### Method Tracks

- A [method track](https://docs.godotengine.org/en/stable/tutorials/animation/animation_track_types.html) calls a function at an exact time: a footstep, a hit box, a spawn.
- Call only methods inside the same scene. If others need to know, the method emits a [signal](../foundations/signals-and-decoupling.md).
- The editor preview does not run method tracks, so a test must.
- Calls are deferred by default. Set `callback_mode_method` to immediate only when the order within a frame matters. Give the reason there.

### Which Tick

- Set `callback_mode_process` of the player or tree to physics when it moves an `AnimatableBody`, supplies root motion, or keys a transform that affects collisions. The default is the drawn frame.
- A Tween on such a value uses `TWEEN_PROCESS_PHYSICS`. Cosmetic Tweens keep the default.
- `ANIMATION_CALLBACK_MODE_PROCESS_MANUAL` with `advance()` steps an animation exactly in a test.

## Verification And Proof

```bash
grep -rnE --exclude-dir=addons --include='*.gd' 'AnimationPlayer.*\.play\(|animation_player\.play\(' .
grep -rnE --exclude-dir=addons --include='*.gd' -A 20 'func _(physics_)?process\(' . | grep create_tween
```

- No hit of the first command plays a player that an active `AnimationTree` uses. The second one shows Tweens that a frame callback creates.
- For each animated property, name its one owner.
- For root motion and `AnimatableBody`, the [frame rate check](physics-and-movement.md#verification-and-proof) passes, and the scene file sets the physics callback.
- A test plays each method track with `advance()` and checks the effect.
- A test drives the state machine through its `travel()` calls and checks `get_current_node()` after each. It fails when a new transition changes the path.
