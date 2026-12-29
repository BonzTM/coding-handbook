class_name HarvestSeason
extends RefCounted
## Rules of one season: at most one harvest for each turn, and a shelter that costs bundles.
## The game and the scenario tests use the same requests, apply() and advance().

enum Action { HARVEST, END_TURN }

const SNAPSHOT_VERSION: int = 1
const LAST_TURN: int = 4
const SHELTER_COST: int = 6
const MAX_YIELD: int = 100
const MAX_QUALITY: int = 99

## LAST_TURN + 1 means that the season is over.
var turn: int = 1
var bundles: int = 0
var last_quality: int = 0

var _yield_per_harvest: int
var _harvested: bool = false
var _random: RandomNumberGenerator = RandomNumberGenerator.new()


func _init(yield_per_harvest: int, random_seed: int) -> void:
	_yield_per_harvest = yield_per_harvest
	_random.seed = random_seed


## Returns false and changes nothing when the rules do not allow the action.
func apply(action: Action) -> bool:
	if turn > LAST_TURN or (action == Action.HARVEST and _harvested):
		return false
	if action == Action.HARVEST:
		bundles += _yield_per_harvest
		last_quality = _random.randi_range(0, MAX_QUALITY)
	else:
		turn += 1
	_harvested = action == Action.HARVEST
	return true


func can_afford_shelter() -> bool:
	return bundles >= SHELTER_COST


## JSON numbers are doubles, so the 64-bit random values are decimal strings.
func to_snapshot() -> Dictionary:
	return {
		"version": SNAPSHOT_VERSION,
		"yield_per_harvest": _yield_per_harvest,
		"turn": turn,
		"bundles": bundles,
		"last_quality": last_quality,
		"harvested": _harvested,
		"random_seed": str(_random.seed),
		"random_state": str(_random.state),
	}


## Returns null when a field is absent or invalid, or when the version is unknown.
static func from_snapshot(data: Dictionary) -> HarvestSeason:
	var limits: Dictionary[String, Array] = {
		"version": [SNAPSHOT_VERSION, SNAPSHOT_VERSION],
		"yield_per_harvest": [1, MAX_YIELD],
		"turn": [1, LAST_TURN + 1],
		"bundles": [0, MAX_YIELD * LAST_TURN],
		"last_quality": [0, MAX_QUALITY],
	}
	for key: String in limits:
		if JsonFields.whole_number(data, key, limits[key][0], limits[key][1]) == null:
			return null
	var random_seed: Variant = JsonFields.wide_integer(data, "random_seed")
	var random_state: Variant = JsonFields.wide_integer(data, "random_state")
	if random_seed == null or random_state == null or not data.get("harvested") is bool:
		return null
	var season: HarvestSeason = HarvestSeason.new(int(data["yield_per_harvest"]), random_seed)
	season.turn = int(data["turn"])
	season.bundles = int(data["bundles"])
	season.last_quality = int(data["last_quality"])
	season._harvested = data["harvested"]
	# Setting the seed also resets the state, so the state comes last.
	season._random.state = random_state
	return season
