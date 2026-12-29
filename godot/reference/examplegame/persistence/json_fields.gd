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
