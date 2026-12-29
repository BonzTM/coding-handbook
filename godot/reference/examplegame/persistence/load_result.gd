class_name LoadResult
extends RefCounted
## What a load produced. Show every outcome except LOADED and NEW_GAME to the player.

enum Outcome { LOADED, NEW_GAME, RECOVERED, UNREADABLE, TOO_NEW }

var outcome: Outcome
## Null only for TOO_NEW.
var state: GameState


func _init(result: Outcome, loaded: GameState = null) -> void:
	outcome = result
	state = loaded
