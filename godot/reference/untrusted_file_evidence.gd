extends SceneTree
## Evidence for "Untrusted Resource Files" in foundations/resources-and-data.md and for
## decisions/0001-json-for-user-settings.md, checked on every engine version.
## Exits 0 while each loader runs a script that the file contains.

const MARKER: String = "user://script_ran.txt"
const SOURCE: String = """extends %s


func _init() -> void:
	FileAccess.open(\\"user://script_ran.txt\\", FileAccess.WRITE)
"""
const VALUE: String = 'Object(RefCounted,"script":Object(GDScript,"script/source":"%s"))'
const RESOURCE: String = """[gd_resource type="Resource" format=3]

[sub_resource type="GDScript" id="1"]
script/source = "%s"

[resource]
script = SubResource("1")
"""


func _initialize() -> void:
	var value: String = VALUE % (SOURCE % "RefCounted")
	var resource: String = RESOURCE % (SOURCE % "Resource")
	var runs: Dictionary[String, bool] = {
		"ConfigFile.load()": _runs("[audio]\nvolume=" + value, "cfg", _load_config),
		"ResourceLoader.load()": _runs(resource, "tres", _load_resource),
		"str_to_var()": _runs(value, "txt", _parse_value),
	}
	for loader: String in runs:
		print("%s runs a script from the file: %s" % [loader, runs[loader]])
	quit(1 if false in runs.values() else 0)


func _runs(content: String, extension: String, loader: Callable) -> bool:
	DirAccess.remove_absolute(MARKER)
	var path: String = "user://hostile." + extension
	var file: FileAccess = FileAccess.open(path, FileAccess.WRITE)
	file.store_string(content)
	file.close()
	loader.call(path)
	return FileAccess.file_exists(MARKER)


func _load_config(path: String) -> void:
	ConfigFile.new().load(path)


func _load_resource(path: String) -> void:
	ResourceLoader.load(path)


func _parse_value(path: String) -> void:
	str_to_var(FileAccess.get_file_as_string(path))
