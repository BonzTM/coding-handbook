extends GutTest
## Replays the balance experiment of the game design handbook through the real rules.

const FIXTURE: String = "res://test/fixtures/scenarios/harvest.json"

var _scenario: Dictionary


func before_all() -> void:
	_scenario = JsonFile.read(FIXTURE)
	assert_eq(_scenario.get("version"), 1.0, "the fixture has a known version")


func test_every_case_matches_its_checkpoints() -> void:
	for case: Dictionary in _scenario["cases"]:
		var checkpoints: Array[Dictionary] = _replay(_season(case), case["commands"], 0)
		assert_eq(_first_difference(case, checkpoints), "", case["name"])


func test_a_season_resumes_from_a_snapshot_after_turn_two() -> void:
	for case: Dictionary in _scenario["cases"]:
		var commands: Array = case["commands"]
		var complete: Array[Dictionary] = _replay(_season(case), commands, 0)
		var season: HarvestSeason = _season(case)
		var next: int = _index_after_turn(commands, 2)
		_replay(season, commands.slice(0, next), 0)
		var stored: String = JSON.stringify(season.to_snapshot())
		var restored: HarvestSeason = HarvestSeason.from_snapshot(JSON.parse_string(stored))
		assert_eq_deep(_replay(restored, commands, next), complete.slice(2))


func test_a_wrong_expectation_names_the_turn() -> void:
	var case: Dictionary = _scenario["cases"][2].duplicate(true)
	var checkpoints: Array[Dictionary] = _replay(_season(case), case["commands"], 0)
	case["bundles_after_turn"][2] = 5
	assert_eq(_first_difference(case, checkpoints), "turn 3: expected 5 bundles, got 4")


func test_a_cosmetic_draw_changes_no_outcome() -> void:
	var case: Dictionary = _scenario["cases"][3]
	var expected: Array[Dictionary] = _replay(_season(case), case["commands"], 0)
	var season: HarvestSeason = _season(case)
	randi()
	assert_eq_deep(_replay(season, case["commands"], 0), expected)


func test_a_rejected_action_changes_nothing() -> void:
	var season: HarvestSeason = _season(_scenario["cases"][0])
	assert_true(season.apply(HarvestSeason.Action.HARVEST))
	var before: Dictionary = season.to_snapshot()
	assert_false(season.apply(HarvestSeason.Action.HARVEST), "the second harvest of a turn")
	assert_eq_deep(season.to_snapshot(), before)


func test_random_state_survives_json_exactly() -> void:
	var snapshot: Dictionary = _season(_scenario["cases"][0]).to_snapshot()
	var copy: HarvestSeason = HarvestSeason.from_snapshot(
		JSON.parse_string(JSON.stringify(snapshot))
	)
	assert_eq_deep(copy.to_snapshot(), snapshot)
	assert_eq(snapshot["random_seed"], "9007199254740993", "a double would lose the last digit")
	for text: String in ["9223372036854775807", "-9223372036854775808"]:
		assert_eq(str(JsonFields.wide_integer({"value": text}, "value")), text)


func test_a_bad_snapshot_is_refused() -> void:
	var good: Dictionary = _season(_scenario["cases"][0]).to_snapshot()
	var bad_values: Dictionary[String, Array] = {
		"version": [2, null],
		"turn": [0, 6, 1.5, "1"],
		"bundles": [-1, 401],
		"harvested": [1, null],
		"random_state": [5, "", "5x", "9223372036854775808"],
	}
	for key: String in bad_values:
		for value: Variant in bad_values[key]:
			var bad: Dictionary = good.duplicate()
			bad[key] = value
			assert_null(HarvestSeason.from_snapshot(bad), "%s = %s" % [key, value])


func _season(case: Dictionary) -> HarvestSeason:
	var random_seed: int = JsonFields.wide_integer(_scenario, "random_seed")
	return HarvestSeason.new(int(case["yield_per_harvest"]), random_seed)


## Returns one checkpoint for each finished turn. A rejected command ends the replay.
func _replay(season: HarvestSeason, commands: Array, first: int) -> Array[Dictionary]:
	var checkpoints: Array[Dictionary] = []
	for index: int in range(first, commands.size()):
		var command: Dictionary = commands[index]
		var action: int = HarvestSeason.Action.get(command["action"], -1)
		var place: String = "turn %d, sequence %d" % [command["turn"], command["sequence"]]
		var accepted: bool = action != -1 and season.turn == int(command["turn"])
		if not accepted or not season.apply(action):
			fail_test("%s: %s was rejected" % [place, command["action"]])
			break
		if action == HarvestSeason.Action.END_TURN:
			checkpoints.append(_checkpoint(season))
	return checkpoints


func _checkpoint(season: HarvestSeason) -> Dictionary:
	return {
		"turn": season.turn - 1,
		"bundles": season.bundles,
		"quality": season.last_quality,
		"affordable": season.can_afford_shelter(),
	}


## Returns an empty text when every checkpoint agrees with the case.
func _first_difference(case: Dictionary, checkpoints: Array[Dictionary]) -> String:
	var expected: Array = case["bundles_after_turn"]
	if checkpoints.size() != expected.size():
		return "expected %d turns, got %d" % [expected.size(), checkpoints.size()]
	var first_affordable: int = 0
	for index: int in checkpoints.size():
		var checkpoint: Dictionary = checkpoints[index]
		if checkpoint["bundles"] != int(expected[index]):
			var values: Array = [checkpoint["turn"], expected[index], checkpoint["bundles"]]
			return "turn %d: expected %d bundles, got %d" % values
		if checkpoint["affordable"] and first_affordable == 0:
			first_affordable = checkpoint["turn"]
	if first_affordable != int(case["first_affordable_turn"]):
		return "shelter is affordable on turn %d" % first_affordable
	return ""


func _index_after_turn(commands: Array, turn: int) -> int:
	for index: int in commands.size():
		if int(commands[index]["turn"]) > turn:
			return index
	return commands.size()
