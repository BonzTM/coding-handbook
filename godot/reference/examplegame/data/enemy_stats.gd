class_name EnemyStats
extends Resource
## Read-only enemy tuning. tools/generate_balance.gd writes the .tres files.

@export var display_name: String = ""
@export var max_health: int = 1
@export var coin_reward: int = 0
