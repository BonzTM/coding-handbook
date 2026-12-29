extends GutTest


class Gameplay:
	extends Node

	var frames: int = 0

	func _process(_delta: float) -> void:
		frames += 1


func after_each() -> void:
	PauseService.set_paused(false)


func test_the_action_has_a_key_and_a_gamepad_button() -> void:
	var types: Array = InputMap.action_get_events("pause").map(
		func(event: InputEvent) -> String: return event.get_class()
	)
	assert_eq(types, ["InputEventKey", "InputEventJoypadButton"])


func test_the_same_action_pauses_and_resumes() -> void:
	watch_signals(PauseService)
	_press("pause")
	assert_true(get_tree().paused)
	assert_signal_emitted_with_parameters(PauseService, "paused_changed", [true])
	_press("pause")
	assert_false(get_tree().paused)
	assert_signal_emitted_with_parameters(PauseService, "paused_changed", [false])


func test_gameplay_stops_and_continues() -> void:
	var gameplay: Gameplay = autofree(Gameplay.new())
	add_child(gameplay)
	PauseService.set_paused(true)
	await get_tree().process_frame
	var frames: int = gameplay.frames
	await get_tree().process_frame
	assert_eq(gameplay.frames, frames, "no frame during the pause")
	PauseService.set_paused(false)
	await get_tree().process_frame
	await get_tree().process_frame
	assert_gt(gameplay.frames, frames)


func test_a_menu_button_resumes() -> void:
	var resume: Button = autofree(Button.new())
	resume.process_mode = Node.PROCESS_MODE_WHEN_PAUSED
	resume.pressed.connect(PauseService.set_paused.bind(false))
	add_child(resume)
	PauseService.set_paused(true)
	resume.grab_focus()
	_press("ui_accept")
	assert_false(get_tree().paused)


func _press(action: String) -> void:
	for is_down: bool in [true, false]:
		var event: InputEventAction = InputEventAction.new()
		event.action = action
		event.pressed = is_down
		get_viewport().push_input(event)
