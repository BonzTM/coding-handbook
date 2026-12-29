extends SceneTree
## Evidence for systems/multiplayer.md, checked on every engine version. A server and a client
## run in one process. Exits 1 and names the statement when one is no longer true.

const FIRST_PORT: int = 42800
const LIMIT_MSEC: int = 5000
const SHORT_TIMEOUT: float = 0.5
const TOKEN: String = "session-token"
const SECRET: int = 42

var _failed: bool = false


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	_expect(
		not await _connects(true, false), "a callback without complete_auth() refuses the client"
	)
	_expect(await _connects(true, true), "the documented handshake connects")
	_expect(not await _connects(false, true), "a wrong token is refused")
	_expect(await _receives(true, []), "a secret is public by default")
	_expect(await _receives(true, [false]), "set_visibility_for(peer, false) alone hides nothing")
	_expect(not await _receives(false, []), "public_visibility = false hides the secret")
	_expect(await _receives(false, [true]), "set_visibility_for(peer, true) then shows it")
	_expect(not await _receives(true, [], true), "a visibility filter hides the secret")
	quit(1 if _failed else 0)


func _expect(holds: bool, statement: String) -> void:
	if not holds:
		_failed = true
		printerr("no longer true: ", statement)


## Returns true when the server accepts the client.
func _connects(good_token: bool, complete: bool) -> bool:
	var server: SceneMultiplayer = _side("Server")
	var client: SceneMultiplayer = _side("Client")
	server.auth_callback = func(id: int, data: PackedByteArray) -> void:
		if data.get_string_from_utf8() != TOKEN:
			server.disconnect_peer(id)
		elif complete:
			server.complete_auth(id)
	client.auth_callback = func(_id: int, _data: PackedByteArray) -> void: pass
	client.peer_authenticating.connect(
		func(id: int) -> void:
			client.send_auth(id, (TOKEN if good_token else "wrong").to_utf8_buffer())
			client.complete_auth(id)
	)
	server.auth_timeout = SHORT_TIMEOUT
	_open(server, client)
	var closed: Array[bool] = [false]
	server.peer_authentication_failed.connect(func(_id: int) -> void: closed[0] = true)
	await _until(func() -> bool: return closed[0] or not server.get_peers().is_empty())
	var accepted: bool = not server.get_peers().is_empty()
	await _close()
	return accepted


## Returns true when the client receives the secret of the server.
func _receives(is_public: bool, for_client: Array[bool], use_filter: bool = false) -> bool:
	var server: SceneMultiplayer = _side("Server")
	var client: SceneMultiplayer = _side("Client")
	var hand: MultiplayerSynchronizer = _add_hand("Server", SECRET)
	var copy: MultiplayerSynchronizer = _add_hand("Client", 0)
	hand.public_visibility = is_public
	if use_filter:
		hand.add_visibility_filter(func(_id: int) -> bool: return false)
	server.peer_connected.connect(
		func(id: int) -> void:
			for shown: bool in for_client:
				hand.set_visibility_for(id, shown)
	)
	_open(server, client)
	await _until(func() -> bool: return not server.get_peers().is_empty())
	var seen: Callable = func() -> bool: return copy.get_parent().get_meta("secret") == SECRET
	await _until(seen, 500)
	var received: bool = seen.call()
	await _close()
	return received


func _side(side_name: String) -> SceneMultiplayer:
	var side: Node = Node.new()
	side.name = side_name
	root.add_child(side)
	var api: SceneMultiplayer = SceneMultiplayer.new()
	set_multiplayer(api, side.get_path())
	return api


func _add_hand(side_name: String, secret: int) -> MultiplayerSynchronizer:
	var hand: Node = Node.new()
	hand.name = "Hand"
	hand.set_meta("secret", secret)
	var synchronizer: MultiplayerSynchronizer = MultiplayerSynchronizer.new()
	synchronizer.name = "Synchronizer"
	synchronizer.replication_config = SceneReplicationConfig.new()
	synchronizer.replication_config.add_property(^".:metadata/secret")
	hand.add_child(synchronizer)
	root.get_node(side_name).add_child(hand)
	return synchronizer


func _open(server: SceneMultiplayer, client: SceneMultiplayer) -> void:
	for port: int in range(FIRST_PORT, FIRST_PORT + 100):
		var host: ENetMultiplayerPeer = ENetMultiplayerPeer.new()
		if host.create_server(port) == OK:
			var guest: ENetMultiplayerPeer = ENetMultiplayerPeer.new()
			_expect(guest.create_client("127.0.0.1", port) == OK, "a client can start")
			server.multiplayer_peer = host
			client.multiplayer_peer = guest
			return
	_expect(false, "a port is free")


func _close() -> void:
	for side_name: String in ["Client", "Server"]:
		var side: Node = root.get_node(side_name)
		var path: NodePath = side.get_path()
		var api: MultiplayerAPI = get_multiplayer(path)
		side.free()
		api.multiplayer_peer.close()
		set_multiplayer(null, path)
	await process_frame


func _until(done: Callable, limit_msec: int = LIMIT_MSEC) -> void:
	var end: int = Time.get_ticks_msec() + limit_msec
	while not done.call() and Time.get_ticks_msec() < end:
		await process_frame
