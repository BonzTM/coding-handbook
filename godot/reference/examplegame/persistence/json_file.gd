class_name JsonFile
extends RefCounted
## Crash-safe JSON storage. Loading JSON cannot run code. Loading ConfigFile or .tres can.

const MAX_BYTES: int = 4 * 1024 * 1024
const BACKUP_SUFFIX: String = ".bak"


## Replaces [param path] only after the new bytes are proven to be on disk.
static func write(path: String, data: Dictionary) -> Error:
	var temporary: String = path + ".tmp"
	var error: Error = _write_verified(temporary, JSON.stringify(data, "\t"))
	if error == OK and FileAccess.file_exists(path):
		error = DirAccess.rename_absolute(path, path + BACKUP_SUFFIX)
	if error == OK:
		error = DirAccess.rename_absolute(temporary, path)
	return error


## Returns an empty Dictionary when the file is absent, too large or not a JSON object.
static func read(path: String) -> Dictionary:
	var file: FileAccess = FileAccess.open(path, FileAccess.READ)
	if file == null or file.get_length() > MAX_BYTES:
		return {}
	var parser: JSON = JSON.new()
	if parser.parse(file.get_as_text()) != OK or not parser.data is Dictionary:
		return {}
	return parser.data


static func _write_verified(path: String, text: String) -> Error:
	var file: FileAccess = FileAccess.open(path, FileAccess.WRITE)
	if file == null:
		return FileAccess.get_open_error()
	var stored: bool = file.store_string(text)
	file.close()
	# A full disk can fail when the buffer drains, after store_string() returned true.
	if stored and FileAccess.get_file_as_string(path) == text:
		return OK
	DirAccess.remove_absolute(path)
	return ERR_FILE_CANT_WRITE
