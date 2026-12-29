# Performance And Profiling

Measure first. No optimization lands without a capture of the bottleneck and numbers from before and after.

## Default Approach

| Concern | Default |
|---|---|
| frame budget | 16.7 ms at 60 FPS for everything together: scripts, physics, rendering, audio. A system that takes 8 ms owns half of it |
| physics tick | [60 per second](../systems/physics-and-movement.md) |
| device | the weakest supported device, not the development machine |
| object pools | none |

### Measure

- Start with the profiler of the editor. ["We have to know where the 'bottlenecks' are"](https://docs.godotengine.org/en/stable/tutorials/performance/cpu_optimization.html). Start it by hand around the scene that you examine, because recording slows the game.
- Use an external C++ profiler, such as Callgrind, only for a bottleneck inside the engine.
- Mobile GPUs [fail in other places](https://docs.godotengine.org/en/stable/tutorials/performance/gpu_optimization.html), such as dense vertex clusters and missing levels of detail. Habits from another engine also need a new measurement.
- Scripts in a hot path are [typed](../foundations/gdscript-style-and-typing.md#types).

### Drawing

- Share one material between objects that look the same. ["The fewer different materials in the scene, the faster the rendering."](https://docs.godotengine.org/en/stable/tutorials/performance/gpu_optimization.html) A material for each instance breaks the batches.
- 2D items on shared textures and materials are drawn together automatically.
- In 3D, merge static meshes that are always visible together, or use a [`MultiMesh`](https://docs.godotengine.org/en/stable/tutorials/performance/using_multimesh.html) for very many copies.
- A `MultiMesh` is drawn completely or not at all. Use one for each area of a large world, so that the hidden ones are skipped.
- Compress [3D textures](../foundations/asset-pipeline.md#texture-compression) for video memory.

### Shader Stutter

An object can cause a hitch when it first appears, because the driver [compiles its pipeline](https://docs.godotengine.org/en/stable/tutorials/performance/pipeline_compilations.html) at that moment. The engine compiles early when it can. Help it:

- Turn on every rendering feature that the game uses in a scene that loads as early as possible, before most assets. Never turn one on or off during play, because that invalidates the compiled pipelines.
- Create effects that appear during play, such as projectiles and explosions, once as hidden nodes while the level loads.
- Do not turn off ubershaders or precompilation.
- The Shader Baker shortens a slow first start. It "will generally not resolve existing stutters". It works for Forward+ and Mobile only, with [limits on a Linux runner](ci-and-release.md#per-platform-concerns).

### Object Pools

GDScript has no garbage collector that a pool could relieve: [nodes](https://docs.godotengine.org/en/stable/classes/class_node.html) are freed explicitly, and [`RefCounted`](https://docs.godotengine.org/en/stable/classes/class_refcounted.html) objects are counted. A pool replaces the ownership of the tree with a manual reset, and a forgotten reset is a new class of bug.

- Add one only when a capture shows that creating objects causes a frame spike. The ADR contains the capture, device, workload, frame budget and the limit that justified it.
- C# has a garbage collector, and it can release native references late. Measure managed allocations and pauses apart from scene creation and rendering.

## Verification And Proof

- The pull request of each optimization has a capture from before and one from after.
- The target scene stays below 16.7 ms on the weakest supported device.
- During a full playthrough, the pipeline compilation monitor of the debugger shows nothing after the loading screens.
- Each pool links to its ADR.
