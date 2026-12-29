extends GutTest

const GOBLIN_SCENE: PackedScene = preload("res://characters/goblin/goblin.tscn")

var _goblin: Goblin


func before_each() -> void:
	_goblin = GOBLIN_SCENE.instantiate()
	add_child_autofree(_goblin)
	watch_signals(_goblin)


func test_damage_reports_old_and_new_health() -> void:
	var full: int = _goblin.stats.max_health
	_goblin.take_damage(3)
	assert_signal_emitted_with_parameters(_goblin, "health_changed", [full, full - 3])


func test_death_pays_the_reward_once() -> void:
	_goblin.take_damage(_goblin.stats.max_health + 5)
	_goblin.take_damage(1)
	assert_signal_emit_count(_goblin, "died", 1)
	assert_signal_emitted_with_parameters(_goblin, "died", [_goblin.stats.coin_reward])
