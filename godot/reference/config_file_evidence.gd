extends SceneTree
## Evidence for decisions/0001-json-for-user-settings.md, checked on every engine version.
## Exits 0 while ConfigFile.load() runs a script that the file contains.

const MARKER: String = "user://script_ran.txt"
const HOSTILE: String = """[audio]
master_volume=Object(RefCounted,"script":Object(GDScript,"script/source":"extends RefCounted


func _init() -> void:
	FileAccess.open(\\"user://script_ran.txt\\", FileAccess.WRITE)
"))
"""


func _initialize() -> void:
	var file: FileAccess = FileAccess.open("user://hostile.cfg", FileAccess.WRITE)
	file.store_string(HOSTILE)
	file.close()
	ConfigFile.new().load("user://hostile.cfg")
	quit(0 if FileAccess.file_exists(MARKER) else 1)
