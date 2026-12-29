extends SceneTree
## Writes data/enemies/*.tres from the balance workbook export.
## With "-- --check" it writes nothing and fails when a file differs from the workbook.

const SOURCE: String = "res://design/balance/enemies.csv"
const TARGET: String = "res://data/enemies"


func _initialize() -> void:
	var check_only: bool = "--check" in OS.get_cmdline_user_args()
	var problems: PackedStringArray = _process_rows(_read_rows(), check_only)
	for problem: String in problems:
		printerr("balance: ", problem)
	print("generate_balance: %d problems" % problems.size())
	quit(1 if problems.size() > 0 else 0)


func _read_rows() -> Array[Dictionary]:
	var rows: Array[Dictionary] = []
	var file: FileAccess = FileAccess.open(SOURCE, FileAccess.READ)
	if file == null:
		return rows
	var header: PackedStringArray = file.get_csv_line()
	while not file.eof_reached():
		var cells: PackedStringArray = file.get_csv_line()
		if cells.size() == header.size():
			var row: Dictionary = {}
			for column: int in header.size():
				row[header[column]] = cells[column]
			rows.append(row)
		elif cells.size() > 1:
			rows.append({"id": cells[0], "error": "wrong number of cells"})
	return rows


func _process_rows(rows: Array[Dictionary], check_only: bool) -> PackedStringArray:
	var problems: PackedStringArray = []
	var expected_files: PackedStringArray = []
	if rows.is_empty():
		problems.append("%s has no rows" % SOURCE)
	for row: Dictionary in rows:
		var file: String = "%s.tres" % row["id"]
		var stats: EnemyStats = EnemyStats.new()
		var row_problems: PackedStringArray = _fill(stats, row)
		if row_problems.is_empty() and file in expected_files:
			row_problems.append("duplicate id")
		if row_problems.is_empty():
			expected_files.append(file)
			row_problems = _apply(stats, TARGET.path_join(file), check_only)
		for problem: String in row_problems:
			problems.append("%s: %s" % [row["id"], problem])
	for file: String in DirAccess.get_files_at(TARGET):
		if file.get_extension() == "tres" and file not in expected_files:
			problems.append("%s has no workbook row" % file)
	return problems


func _fill(stats: EnemyStats, row: Dictionary) -> PackedStringArray:
	var problems: PackedStringArray = []
	if row.has("error"):
		return [row["error"]]
	if not (row["id"] as String).is_valid_ascii_identifier():
		return ["id is not a valid file name"]
	for property: Dictionary in _exported(stats):
		var text: String = row.get(property["name"], "")
		var value: Variant = _convert(text, property["type"])
		if value == null:
			problems.append("%s is missing or invalid" % property["name"])
		else:
			stats.set(property["name"], value)
	if row.size() != _exported(stats).size() + 1:
		problems.append("columns do not match EnemyStats")
	return problems


func _apply(stats: EnemyStats, path: String, check_only: bool) -> PackedStringArray:
	if not check_only:
		var error: Error = ResourceSaver.save(stats, path)
		return [] if error == OK else [error_string(error)]
	if not ResourceLoader.exists(path):
		return ["%s is missing" % path]
	var committed: EnemyStats = load(path) as EnemyStats
	for property: Dictionary in _exported(stats):
		if committed == null or committed.get(property["name"]) != stats.get(property["name"]):
			return ["%s differs from the workbook" % path]
	return []


func _exported(stats: EnemyStats) -> Array[Dictionary]:
	var wanted: int = PROPERTY_USAGE_SCRIPT_VARIABLE | PROPERTY_USAGE_STORAGE
	return stats.get_property_list().filter(
		func(property: Dictionary) -> bool: return property["usage"] & wanted == wanted
	)


func _convert(text: String, type: int) -> Variant:
	match type:
		TYPE_INT:
			return text.to_int() if text.is_valid_int() else null
		TYPE_FLOAT:
			return text.to_float() if text.is_valid_float() else null
		TYPE_STRING:
			return text if not text.is_empty() else null
	return null
