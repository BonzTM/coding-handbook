extends GutTest


func before_each() -> void:
	TranslationServer.set_locale("en")


func after_all() -> void:
	TranslationServer.set_locale("en")


func test_every_enemy_name_is_a_key() -> void:
	var stats: EnemyStats = load("res://data/enemies/goblin.tres")
	assert_eq(tr(stats.display_name), "Goblin")


func test_a_count_selects_the_plural_form() -> void:
	assert_eq(tr_n("COINS", "COINS_PLURAL", 1) % 1, "1 coin")
	assert_eq(tr_n("COINS", "COINS_PLURAL", 3) % 3, "3 coins")
	TranslationServer.set_locale("de")
	assert_eq(tr_n("COINS", "COINS_PLURAL", 3) % 3, "3 Münzen")


func test_a_context_separates_equal_keys() -> void:
	assert_eq(tr("CLOSE", "Actions"), "Close")
	assert_eq(tr("CLOSE", "Distance"), "Near")
