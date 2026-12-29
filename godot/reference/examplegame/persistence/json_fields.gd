class_name JsonFields
extends RefCounted
## Typed reads from untrusted JSON. Each returns null when the value is absent or invalid.


static func whole_number(data: Dictionary, key: String, minimum: int, maximum: int) -> Variant:
	var value: Variant = data.get(key)
	if not (value is float or value is int) or value != floorf(value):
		return null
	return int(value) if value >= minimum and value <= maximum else null


static func number(data: Dictionary, key: String, minimum: float, maximum: float) -> Variant:
	var value: Variant = data.get(key)
	if not (value is float or value is int):
		return null
	return float(value) if value >= minimum and value <= maximum else null


## A 64-bit integer that was stored as a decimal string, because a JSON number loses digits.
static func wide_integer(data: Dictionary, key: String) -> Variant:
	var value: Variant = data.get(key)
	if not value is String or not (value as String).is_valid_int():
		return null
	var text: String = value
	var digits: String = text.trim_prefix("-")
	var largest: String = "9223372036854775808" if text.begins_with("-") else "9223372036854775807"
	# to_int() logs an engine error when the number does not fit.
	if digits.length() > largest.length():
		return null
	if digits.length() == largest.length() and digits > largest:
		return null
	return text.to_int()
