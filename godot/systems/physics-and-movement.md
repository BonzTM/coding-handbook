# Physics And Movement

Movement that is equal at every frame rate, the choice of the body, and collision layers. The 3D classes follow the same rules as the 2D names here.

## Default Approach

### The Physics Tick

`_process(delta)` runs once for each drawn frame, at a changing rate. `_physics_process(delta)` runs [at a fixed rate](https://docs.godotengine.org/en/stable/tutorials/scripting/idle_and_physics_processing.html), 60 times per second by default.

- Everything that uses the physics engine runs in `_physics_process()`: moving a body, forces, raycasts, overlap queries. "`_process()` is not synchronized with physics", so a body that moves there jitters and misses collisions.
- Drawing, interface and cosmetic effects run in `_process()`.
- Change one value in one of the two callbacks, never in both.
- Read continuous input next to the movement that it drives. [input-handling.md](../foundations/input-handling.md) owns single events.

### Delta

- Multiply each rate by `delta`, in both callbacks: movement, acceleration, gravity, smoothing, timers.
- The one exception is `move_and_slide()`. It ["automatically includes the timestep"](https://docs.godotengine.org/en/stable/tutorials/physics/physics_introduction.html). Give it `velocity` in units per second. Gravity and acceleration still change `velocity` with `delta`.
- `move_and_collide()` takes a distance. Pass `velocity * delta`.
- Never write the tick rate into code, as in `velocity / 60.0` or a timer that counts frames. A different tick rate must not change the speed of the game.

### Physics Engine

Set `physics/3d/physics_engine` to `Jolt Physics` in a 3D project. It is the default of the Project Manager since Godot 4.6. Without the key, a project gets `DEFAULT`, which is ["currently equivalent"](https://docs.godotengine.org/en/stable/classes/class_projectsettings.html) to the older GodotPhysics3D. A later change alters contacts, joints and soft bodies, so it needs an ADR. The setting does not affect 2D.

A change of the tick rate also needs an ADR. It multiplies the physics work of the whole project.

### Choose The Body

Choose by [who controls the motion](https://docs.godotengine.org/en/stable/tutorials/physics/physics_introduction.html).

| Body | Controlled by | Use for | Never |
|---|---|---|---|
| `StaticBody2D` | nobody | walls, floors | move it from a script |
| `AnimatableBody2D` | code or an animation. It pushes other bodies | platforms, doors, elevators | combine `sync_to_physics` with [`move_and_collide()`](https://docs.godotengine.org/en/stable/classes/class_animatablebody2d.html) |
| `CharacterBody2D` | your code | players, characters | expect gravity or friction. You write them |
| `RigidBody2D` | the physics engine. You apply forces | crates, debris, physical projectiles | set `position` or `linear_velocity` each frame. Use forces or `_integrate_forces()` |
| `Area2D` | nobody. It detects and does not block | hit boxes, pickups, triggers, gravity and audio zones | expect a collision response |

Do not use a `RigidBody2D` for the player to save work. You then fight the simulation with position writes. React to an area through `body_entered` and `area_entered`, not by reading its overlap list in `_process()`.

### Collision Layers

- `collision_layer` says where the object is. `collision_mask` says what it looks for.
- Name each used layer in Project Settings > Layer Names. A bare bit number in a scene or script does not pass review.
- Record number, name, members and mask of each layer in `docs/project-settings.md`, and update it with each new layer.
- Detect in one direction. The coin looks for the player, and the player does not look for coins. If everything looks for everything, nobody can tell which pairs are intended.
- Set layers and masks in the scene, where the diff shows them. Use code only when the value changes during play.

## Verification And Proof

```bash
grep -rn --exclude-dir=addons --include='*.gd' -A 20 'func _process(' . | grep -E 'move_and_slide|move_and_collide|apply_force|apply_impulse'
```

- Review each hit.
- Run the game with `godot --max-fps 30` and `--max-fps 120`. The distance per second must be equal. Do not use `--fixed-fps`. It ["disables real-time synchronization"](https://docs.godotengine.org/en/stable/tutorials/editor/command_line_tutorial.html), so distance per real second has no meaning.
- Each used layer has a name in Project Settings > Layer Names, and the table in `docs/project-settings.md` equals the scenes.
- Pure rules, such as a speed curve, have a unit test. Movement in a scene has an [integration test](../quality/testing.md).
