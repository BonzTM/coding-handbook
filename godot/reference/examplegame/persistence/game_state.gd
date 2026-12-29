class_name GameState
extends RefCounted
## Player progress and its save schema. Every new field raises VERSION and adds a migration.

const VERSION: int = 2
const MAX_COUNT: int = 1_000_000_000

var coins: int = 0
## Added in version 2.
var goblins_defeated: int = 0


func to_dictionary() -> Dictionary:
	return {"version": VERSION, "coins": coins, "goblins_defeated": goblins_defeated}


## Returns 0 when the version is absent or invalid.
static func version_of(data: Dictionary) -> int:
	var version: Variant = JsonFields.whole_number(data, "version", 1, MAX_COUNT)
	return 0 if version == null else version


## Returns null when a field is absent or invalid. The caller then tries the backup.
static func from_dictionary(data: Dictionary) -> GameState:
	var version: int = version_of(data)
	if version < 1 or version > VERSION:
		return null
	var current: Dictionary = _migrate(data, version)
	var saved_coins: Variant = JsonFields.whole_number(current, "coins", 0, MAX_COUNT)
	var saved_defeats: Variant = JsonFields.whole_number(current, "goblins_defeated", 0, MAX_COUNT)
	if saved_coins == null or saved_defeats == null:
		return null
	var state: GameState = GameState.new()
	state.coins = saved_coins
	state.goblins_defeated = saved_defeats
	return state


static func _migrate(data: Dictionary, from_version: int) -> Dictionary:
	var current: Dictionary = data.duplicate(true)
	if from_version < 2:
		current = _migrate_v1_to_v2(current)
	return current


static func _migrate_v1_to_v2(data: Dictionary) -> Dictionary:
	data["goblins_defeated"] = 0
	data["version"] = 2
	return data
