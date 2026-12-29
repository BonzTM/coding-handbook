extends Node

const GOBLIN_SCENE: PackedScene = preload("res://characters/goblin/goblin.tscn")

var _state: GameState = GameState.new()


func _ready() -> void:
	var settings: PlayerSettings = SaveService.load_settings()
	AudioServer.set_bus_volume_linear(AudioServer.get_bus_index("Master"), settings.master_volume)
	var loaded: LoadResult = SaveService.load_game()
	if loaded.state != null:
		_state = loaded.state
	_spawn_goblin()
	var version: String = ProjectSettings.get_setting("application/config/version")
	print("examplegame %s ready" % version)


func _spawn_goblin() -> void:
	var goblin: Goblin = GOBLIN_SCENE.instantiate()
	goblin.died.connect(_on_goblin_died)
	add_child(goblin)


func _on_goblin_died(coin_reward: int) -> void:
	_state.coins += coin_reward
	_state.goblins_defeated += 1
	var error: Error = SaveService.save_game(_state)
	if error != OK:
		push_error("save failed: %s" % error_string(error))
