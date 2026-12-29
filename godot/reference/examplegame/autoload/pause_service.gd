extends Node
## The only code that pauses the game. It works while the game runs and while it is paused.

signal paused_changed(is_paused: bool)


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("pause"):
		set_paused(not get_tree().paused)
		get_viewport().set_input_as_handled()


func set_paused(is_paused: bool) -> void:
	if get_tree().paused == is_paused:
		return
	get_tree().paused = is_paused
	paused_changed.emit(is_paused)
