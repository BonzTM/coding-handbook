extends SceneTree
## Prints a CycloneDX SBOM: the game, the engine, the engine's third-party code and the addons.

## Used by the gate only. export_presets.cfg keeps these out of the game.
const DEVELOPMENT_ADDONS: PackedStringArray = ["gut"]


func _initialize() -> void:
	var components: Array[Dictionary] = [_engine()]
	for part: Dictionary in Engine.get_copyright_info():
		var licenses: PackedStringArray = []
		for section: Dictionary in part["parts"]:
			if section["license"] not in licenses:
				licenses.append(section["license"])
		components.append(_component(part["name"], "", licenses))
	components.append_array(_addons())
	var sbom: Dictionary = {
		"bomFormat": "CycloneDX",
		"specVersion": "1.6",
		"version": 1,
		"metadata": {"component": _game()},
		"components": components,
	}
	print(JSON.stringify(sbom, "  "))
	quit()


func _game() -> Dictionary:
	return {
		"type": "application",
		"name": ProjectSettings.get_setting("application/config/name"),
		"version": ProjectSettings.get_setting("application/config/version"),
	}


func _engine() -> Dictionary:
	var info: Dictionary = Engine.get_version_info()
	var version: String = "%d.%d.%d" % [info["major"], info["minor"], info["patch"]]
	var engine: Dictionary = _component("godot", version, ["MIT"])
	engine["type"] = "framework"
	engine["purl"] = "pkg:github/godotengine/godot@%s" % info["hash"]
	return engine


func _addons() -> Array[Dictionary]:
	var addons: Array[Dictionary] = []
	for folder: String in DirAccess.get_directories_at("res://addons"):
		var config: ConfigFile = ConfigFile.new()
		var known: bool = config.load("res://addons/%s/plugin.cfg" % folder) == OK
		if folder not in DEVELOPMENT_ADDONS:
			var version: String = config.get_value("plugin", "version", "") if known else ""
			addons.append(_component(folder, version, []))
	return addons


func _component(name: String, version: String, licenses: PackedStringArray) -> Dictionary:
	var component: Dictionary = {"type": "library", "name": name}
	if not version.is_empty():
		component["version"] = version
	if not licenses.is_empty():
		component["licenses"] = []
		for license: String in licenses:
			component["licenses"].append({"license": {"name": license}})
	return component
