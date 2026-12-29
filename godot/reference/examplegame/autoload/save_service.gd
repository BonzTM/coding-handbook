extends Node
## The only code that reads or writes user:// files.

const SAVE_PATH: String = "user://save.json"
const SETTINGS_PATH: String = "user://settings.json"


## Refuses to replace a save that a newer build wrote.
func save_game(state: GameState, path: String = SAVE_PATH) -> Error:
	if GameState.version_of(JsonFile.read(path)) > GameState.VERSION:
		return ERR_FILE_UNRECOGNIZED
	return JsonFile.write(path, state.to_dictionary())


func load_game(path: String = SAVE_PATH) -> LoadResult:
	var data: Dictionary = JsonFile.read(path)
	if GameState.version_of(data) > GameState.VERSION:
		return LoadResult.new(LoadResult.Outcome.TOO_NEW)
	var state: GameState = GameState.from_dictionary(data)
	if state != null:
		return LoadResult.new(LoadResult.Outcome.LOADED, state)
	return _load_backup(path)


func save_settings(settings: PlayerSettings, path: String = SETTINGS_PATH) -> Error:
	return JsonFile.write(path, settings.to_dictionary())


func load_settings(path: String = SETTINGS_PATH) -> PlayerSettings:
	return PlayerSettings.from_dictionary(JsonFile.read(path))


func _load_backup(path: String) -> LoadResult:
	var backup: String = path + JsonFile.BACKUP_SUFFIX
	var had_files: bool = FileAccess.file_exists(path) or FileAccess.file_exists(backup)
	var state: GameState = GameState.from_dictionary(JsonFile.read(backup))
	if FileAccess.file_exists(path):
		# Keep the evidence, and stop the next save from rotating it over the good backup.
		DirAccess.rename_absolute(path, path + ".corrupt")
	if state != null:
		return LoadResult.new(LoadResult.Outcome.RECOVERED, state)
	var outcome: LoadResult.Outcome = LoadResult.Outcome.NEW_GAME
	if had_files:
		outcome = LoadResult.Outcome.UNREADABLE
	return LoadResult.new(outcome, GameState.new())
