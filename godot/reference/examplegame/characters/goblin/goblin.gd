class_name Goblin
extends Node2D

## Emitted after damage is applied.
signal health_changed(old_value: int, new_value: int)
## Emitted once, when health reaches zero.
signal died(coin_reward: int)

@export var stats: EnemyStats

var health: int = 0


func _ready() -> void:
	health = stats.max_health


func take_damage(amount: int) -> void:
	if health == 0 or amount <= 0:
		return
	var old_value: int = health
	health = maxi(health - amount, 0)
	health_changed.emit(old_value, health)
	if health == 0:
		died.emit(stats.coin_reward)
