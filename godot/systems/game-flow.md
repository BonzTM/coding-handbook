# Game Flow

Scene transitions, pause, loading and quitting. Each of the four has exactly one owner in the project.

## Default Approach

The tree has one current scene and a few autoloads. The scene dies at a transition. Everything that must continue is an autoload.

### Transitions

- Use `get_tree().change_scene_to_packed(scene)`. Use `change_scene_to_file(path)` only where a pause for loading is acceptable. It reads from the disk at that moment.
- Check the returned [`Error`](https://docs.godotengine.org/en/stable/classes/class_scenetree.html). Otherwise a failed transition is a black screen.
- After the call, the outgoing scene is already outside the tree. Its `get_tree()` is null, and `current_scene` is null too, until the new scene arrives at the end of the frame. Do nothing with the tree after the call.
- Set `get_tree().paused = false` in each transition. The value belongs to the tree, so the next scene would start frozen.
- Never give a node of the old scene to the new one. State crosses in an autoload or a `Resource`.

Swap scenes yourself only when something must stay visible during the change, such as a fade or a permanent HUD. Then one transition autoload is the only code that replaces the scene, and the others ask it. Follow the [official example](https://docs.godotengine.org/en/stable/tutorials/scripting/singletons_autoload.html):

1. Defer the swap with `call_deferred()`, because the current scene "may still be executing code".
2. Free the current scene. Instantiate the new one and add it under `get_tree().root`.
3. Set `get_tree().current_scene`. Without this, `change_scene_to_file()` and `reload_current_scene()` stop working.

You can also [hide a scene or detach it](https://docs.godotengine.org/en/stable/tutorials/scripting/change_scenes_manually.html) with `remove_child()`. Both keep its memory. A detached node gets no frames, input or group calls. If nobody adds or frees it again, it is a leak. Write down which one you chose for each scene.

### What Survives

Autoloads exist before the main scene and are always loaded. Keep this set small: the [music player](audio.md), the transition overlay (a `CanvasLayer` above every scene) and the [save service](save-and-load.md). "It must survive a transition" justifies an [autoload](../foundations/scene-and-node-architecture.md#autoloads). "It is convenient" does not. Never free one.

### Pause

- One place sets `get_tree().paused`: a pause autoload or the pause menu. Physics and the callbacks of paused nodes [stop](https://docs.godotengine.org/en/stable/tutorials/scripting/pausing_games.html). Signals still work.
- The pause menu has `PROCESS_MODE_WHEN_PAUSED`. With the default mode, it freezes itself, and the game is stuck.
- Gameplay keeps the default mode. `PROCESS_MODE_ALWAYS` is only for music and the overlay. On a gameplay node it hides a bug, and the node gets no physics anyway.

### Loading

`load()` freezes the frame. A loading screen uses the [threaded loader](https://docs.godotengine.org/en/stable/tutorials/io/background_loading.html):

```gdscript
const NEXT: String = "res://levels/level_02.tscn"

@onready var _bar: ProgressBar = %ProgressBar


func _ready() -> void:
	if ResourceLoader.load_threaded_request(NEXT) != OK:
		_fail_to_menu()


func _process(_delta: float) -> void:
	var progress: Array = []
	match ResourceLoader.load_threaded_get_status(NEXT, progress):
		ResourceLoader.THREAD_LOAD_IN_PROGRESS:
			_bar.value = progress[0]  # 0.0 .. 1.0
		ResourceLoader.THREAD_LOAD_LOADED:
			var scene: PackedScene = ResourceLoader.load_threaded_get(NEXT)
			if get_tree().change_scene_to_packed(scene) != OK:
				_fail_to_menu()
		_:
			_fail_to_menu()  # THREAD_LOAD_FAILED or THREAD_LOAD_INVALID_RESOURCE


func _fail_to_menu() -> void:
	set_process(false)
	if get_tree().change_scene_to_file("res://ui/main_menu/main_menu.tscn") != OK:
		push_error("the main menu did not load")
```

- Call `load_threaded_get()` only after the status is `THREAD_LOAD_LOADED`. Before that, it blocks like `load()`.
- Handle both failure states. Otherwise the screen waits forever for a broken path.
- Keep `use_sub_threads` at `false`. It ["may affect the main thread"](https://docs.godotengine.org/en/stable/classes/class_resourceloader.html). A change needs a measurement and an ADR.
- The threaded loader is still `ResourceLoader`. Use it [only for `res://`](../foundations/resources-and-data.md#untrusted-resource-files).

### Quitting

- One autoload, normally the save service, handles `NOTIFICATION_WM_CLOSE_REQUEST`. It saves, then calls `get_tree().quit()`.
- A Quit button never calls `quit()`, because that [skips the save](https://docs.godotengine.org/en/stable/tutorials/inputs/handling_quit_requests.html). It calls `get_tree().root.propagate_notification(NOTIFICATION_WM_CLOSE_REQUEST)`.
- Set `get_tree().auto_accept_quit = false` only when the handler can cancel the quit, for example with a question.
- Mobile systems send `NOTIFICATION_APPLICATION_PAUSED` instead. Save at once and synchronously. iOS gives you about 5 seconds.
- On Android, the Back button quits by default (`quit_on_go_back`) and sends `NOTIFICATION_WM_GO_BACK_REQUEST`. Decide whether you want that.
- An exit code for `quit()` is between 0 and 125.

## Verification And Proof

- Transition: hold a `weakref()` to the old scene, change the scene and wait one frame. The old scene is freed, the new one is `current_scene`, `paused` is false, and each autoload is still there. An invalid `PackedScene` returns its error to the caller.
- Pause: a gameplay node stops, and the menu still gets input.
- Loading: poll a real scene, and fail the test after a fixed number of frames. A wrong path takes the failure branch.
- Quit: send `NOTIFICATION_WM_CLOSE_REQUEST`. The save file changes before the exit.

```bash
grep -rnE --exclude-dir=addons --include='*.gd' 'use_sub_threads *= *true|load_threaded_request\(.*, *true' .   # nothing, or an ADR
grep -rn --exclude-dir=addons --include='*.gd' 'get_tree().quit(' .   # only the quit handler, tools and tests
```
