extends GutTest
## verify.sh runs this folder with a 1 KiB file size limit. Do not run it with the other tests.

const PATH: String = "user://full_disk.json"


func test_failed_write_keeps_the_previous_save() -> void:
	var good: Dictionary = {"version": 1.0}
	assert_eq(JsonFile.write(PATH, good), OK)
	# The small case fails when the buffer drains. The large case fails inside store_string().
	for size: int in [2000, 200_000]:
		var error: Error = JsonFile.write(PATH, {"text": "x".repeat(size)})
		assert_eq(error, ERR_FILE_CANT_WRITE, "size %d" % size)
		assert_eq(JsonFile.read(PATH), good, "size %d" % size)
		assert_false(FileAccess.file_exists(PATH + ".tmp"), "size %d" % size)
