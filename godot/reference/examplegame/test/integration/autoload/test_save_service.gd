extends GutTest

const PATH: String = "user://test_save.json"
const SETTINGS: String = "user://test_settings.json"
const MARKER: String = "user://script_ran.txt"
const VERSION_1_FIXTURE: String = "res://test/fixtures/saves/save_v1.json"


func after_each() -> void:
	for suffix: String in ["", ".bak", ".tmp", ".corrupt"]:
		DirAccess.remove_absolute(PATH + suffix)
		DirAccess.remove_absolute(SETTINGS + suffix)


func test_round_trip_keeps_every_field() -> void:
	assert_eq(SaveService.save_game(_state(7, 2), PATH), OK)
	var loaded: LoadResult = SaveService.load_game(PATH)
	assert_eq(loaded.outcome, LoadResult.Outcome.LOADED)
	assert_eq(loaded.state.to_dictionary(), {"version": 2, "coins": 7, "goblins_defeated": 2})


func test_version_1_save_migrates() -> void:
	_put(PATH, FileAccess.get_file_as_string(VERSION_1_FIXTURE))
	var loaded: LoadResult = SaveService.load_game(PATH)
	assert_eq(loaded.outcome, LoadResult.Outcome.LOADED)
	assert_eq(loaded.state.coins, 12)
	assert_eq(loaded.state.goblins_defeated, 0)


func test_unreadable_save_falls_back_to_the_backup() -> void:
	SaveService.save_game(_state(1, 0), PATH)
	SaveService.save_game(_state(2, 0), PATH)
	for bad: String in ["", "{", "[]", '{"coins": 2}', '{"version": 2, "coins": "x"}']:
		_put(PATH, bad)
		var loaded: LoadResult = SaveService.load_game(PATH)
		assert_eq(loaded.outcome, LoadResult.Outcome.RECOVERED, bad)
		assert_eq(loaded.state.coins, 1, bad)


func test_saving_after_recovery_keeps_the_good_backup() -> void:
	SaveService.save_game(_state(1, 0), PATH)
	SaveService.save_game(_state(2, 0), PATH)
	_put(PATH, "{")
	var recovered: GameState = SaveService.load_game(PATH).state
	SaveService.save_game(recovered, PATH)
	_put(PATH, "{")
	assert_eq(SaveService.load_game(PATH).state.coins, 1)


func test_newer_save_is_refused_and_left_unchanged() -> void:
	var newer: String = '{"version": 99, "coins": 5}'
	_put(PATH, newer)
	assert_eq(SaveService.load_game(PATH).outcome, LoadResult.Outcome.TOO_NEW)
	assert_eq(SaveService.save_game(_state(0, 0), PATH), ERR_FILE_UNRECOGNIZED)
	assert_eq(FileAccess.get_file_as_string(PATH), newer)


func test_absent_save_starts_a_new_game() -> void:
	assert_eq(SaveService.load_game(PATH).outcome, LoadResult.Outcome.NEW_GAME)


func test_settings_round_trip_and_reject_bad_values() -> void:
	var settings: PlayerSettings = PlayerSettings.new()
	settings.master_volume = 0.25
	SaveService.save_settings(settings, SETTINGS)
	assert_almost_eq(SaveService.load_settings(SETTINGS).master_volume, 0.25, 0.0001)
	for bad: String in ["{", '{"master_volume": 9}', '{"master_volume": "loud"}']:
		_put(SETTINGS, bad)
		assert_almost_eq(SaveService.load_settings(SETTINGS).master_volume, 0.8, 0.0001, bad)


func test_settings_of_another_version_keep_their_valid_fields() -> void:
	for text: String in ['{"version": 99, "master_volume": 0.25}', '{"master_volume": 0.25}']:
		_put(SETTINGS, text)
		assert_almost_eq(SaveService.load_settings(SETTINGS).master_volume, 0.25, 0.0001, text)


func test_settings_file_cannot_run_code() -> void:
	var source: String = "extends RefCounted\n\n\nfunc _init() -> void:\n\t%s\n"
	source = source % 'FileAccess.open(\\"%s\\", FileAccess.WRITE)' % MARKER
	var hostile: String = 'Object(RefCounted,"script":Object(GDScript,"script/source":"%s"))'
	_put(SETTINGS, "[audio]\nmaster_volume=" + hostile % source)
	assert_almost_eq(SaveService.load_settings(SETTINGS).master_volume, 0.8, 0.0001)
	assert_false(FileAccess.file_exists(MARKER), "loading settings ran a script")


func _state(coins: int, defeats: int) -> GameState:
	var state: GameState = GameState.new()
	state.coins = coins
	state.goblins_defeated = defeats
	return state


func _put(path: String, text: String) -> void:
	var file: FileAccess = FileAccess.open(path, FileAccess.WRITE)
	file.store_string(text)
	file.close()
