extends SceneTree
## Writes a save of the current version to test/fixtures/saves/. Run it before you change the
## schema. Give each field a value that is not its default. A fixture is never replaced.


func _initialize() -> void:
	var state: GameState = GameState.new()
	state.coins = 7
	state.goblins_defeated = 2
	var path: String = "res://test/fixtures/saves/save_v%d.json" % GameState.VERSION
	if FileAccess.file_exists(path):
		printerr("%s exists. Fixtures do not change." % path)
		quit(1)
		return
	var error: Error = JsonFile.write(path, state.to_dictionary())
	print("%s: %s" % [path, error_string(error)])
	quit(0 if error == OK else 1)
