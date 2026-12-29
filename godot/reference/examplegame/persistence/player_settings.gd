class_name PlayerSettings
extends RefCounted
## User settings. An invalid field falls back to its default, so one bad value keeps the rest.

const VERSION: int = 1

var master_volume: float = 0.8


func to_dictionary() -> Dictionary:
	return {"version": VERSION, "master_volume": master_volume}


static func from_dictionary(data: Dictionary) -> PlayerSettings:
	var settings: PlayerSettings = PlayerSettings.new()
	var volume: Variant = JsonFields.number(data, "master_volume", 0.0, 1.0)
	if volume != null:
		settings.master_volume = volume
	return settings
