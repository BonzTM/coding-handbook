extends SceneTree
## Loads every first-party script. Import, GUT and export all exit 0 when a script does not
## compile, so this is the check that enforces typing and syntax.


func _initialize() -> void:
	var failed: int = _check_directory("res://")
	print("check_scripts: %d failed" % failed)
	quit(1 if failed > 0 else 0)


func _check_directory(path: String) -> int:
	var failed: int = 0
	for directory: String in DirAccess.get_directories_at(path):
		if directory != "addons" and not directory.begins_with("."):
			failed += _check_directory(path.path_join(directory))
	for file: String in DirAccess.get_files_at(path):
		if file.get_extension() == "gd" and not _compiles(path.path_join(file)):
			failed += 1
	return failed


func _compiles(path: String) -> bool:
	var script: GDScript = load(path) as GDScript
	if script != null and (script.can_instantiate() or script.is_abstract()):
		return true
	printerr("script does not compile: ", path)
	return false
