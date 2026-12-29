# Multiplayer

The server runs the game. Clients send what the player wants to do and show the result. This page uses the [high-level multiplayer API](https://docs.godotengine.org/en/stable/tutorials/networking/high_level_multiplayer.html) of the engine.

## Default Approach

- The server simulates and decides. A game that a player hosts, and peer-to-peer, change every assumption about trust. They need an ADR.
- One session manager creates the peer, handles its signals and offers typed signals, such as `player_joined(id: int)`, to the game. No other code uses a `MultiplayerPeer`, so that you can change the transport without a change to the game. If it is an autoload, follow [add-an-autoload.md](../recipes/add-an-autoload.md).
- Check the `Error` of `create_server()` and `create_client()`.
- Handle `peer_connected` and `peer_disconnected` everywhere, and `connected_to_server`, `connection_failed` and `server_disconnected` on clients. A client that ignores `server_disconnected` plays alone without knowing it.
- Set `auth_callback` on both sides, or "peers will be automatically accepted as soon as they connect". See [Login](#login).
- Set `refuse_new_connections` when the session is full or has started.
- The server has the peer ID 1. Clients have random positive IDs.

### Transport

| Peer | Use for |
|---|---|
| `ENetMultiplayerPeer` | desktop and mobile. The default. It uses UDP |
| `WebSocketMultiplayerPeer` | web. ENet does not work there. A C# project [cannot export to the web](../foundations/gdscript-vs-csharp.md) |
| `WebRTCMultiplayerPeer` | peer-to-peer, also on the web. It needs an external signaling server and the ADR above |

### Encryption

> **Warning.** ENet and `ws://` send everything in clear text, also the login token for `auth_callback`. A server on the internet uses DTLS or `wss://`.

- **ENet:** configure `peer.host` before you assign the peer to `multiplayer`. Directly after `create_server()`, call [`dtls_server_setup(TLSOptions.server(key, certificate))`](https://docs.godotengine.org/en/stable/classes/class_enetconnection.html). Directly after `create_client()`, call `dtls_client_setup(hostname, TLSOptions.client())`.
- **WebSocket:** use a `wss://` URL. End TLS at the reverse proxy, or pass `TLSOptions.server()` to `create_server()`.
- Never ship `TLSOptions.client_unsafe()`. It accepts every certificate.
- Load the private key from a file outside the project. A file in `res://` goes to every player.
- Send a short-lived token for one session, never an account password.

### Login

[`SceneMultiplayer`](https://docs.godotengine.org/en/stable/classes/class_scenemultiplayer.html) accepts a peer only after **both** sides called `complete_auth()`. Without that call, each login fails after `auth_timeout`, 3 seconds by default. Keep it above 0, so that a login cannot hang forever.

1. The client connects a handler to `peer_authenticating`. The handler calls `send_auth(1, token)` and `complete_auth(1)`.
2. The server gets the token in its `auth_callback(id, data)`. If it is valid, the server calls `complete_auth(id)`. Otherwise it calls `disconnect_peer(id)`.
3. `peer_connected` fires on both sides. On a failure, `peer_authentication_failed` fires instead.

The client also needs an `auth_callback`, even one that does nothing, because `peer_authenticating` fires only with it. [multiplayer_evidence.gd](../reference/multiplayer_evidence.gd) runs this login.

### RPCs

`@rpc` means `@rpc("authority", "call_remote", "reliable", 0)`.

| Setting | Rule |
|---|---|
| `"authority"` | everything that the server sends to clients |
| `"any_peer"` | only a request from a client to the server. It is a trust boundary: apply [Server Authority](#server-authority) |
| `"call_local"` | only when the sender must also run it, for example a host that plays. Otherwise the host runs the effect twice |
| `"reliable"` | single changes: spawn, death, inventory |
| `"unreliable"` | streams where the next value replaces the last one: positions |
| `"unreliable_ordered"` | only on its own channel. Packets of different sizes on one such channel cause loss |

- The signatures of all RPCs are a contract. The engine compares a checksum, and peers with different scripts cannot communicate. Release client and server from one commit, and name a changed signature in the release notes.
- Give each parameter a type. Send plain values, never objects.

### Server Authority

The guide says: "Treat all client input as untrusted."

- A client sends an [action](../foundations/input-handling.md), never a result. It never decides a position, a hit, an inventory change or the end of a match.
- Each `"any_peer"` function starts in this order. On a failure it returns and changes nothing.
  1. Read the caller from `multiplayer.get_remote_sender_id()`. An ID in the arguments comes from the attacker.
  2. Check the rate limit of this peer, so that invalid calls also count. Slow down or disconnect a peer that exceeds it. Actions such as fire, interact and chat each need a limit.
  3. Check that the caller owns the entity.
  4. Check the type and the range of each argument.
- The server has authority over each node by default. Give a client authority with `set_multiplayer_authority()` only over a node that holds its own input or cosmetics, never over state that other players rely on. Guard the code of the authority with `is_multiplayer_authority()`.
- Run the server with `--headless` from a [dedicated server export](../operations/ci-and-release.md#export-presets).

### Replication

Use the nodes of the engine. Your own replication with RPCs needs an ADR.

- [`MultiplayerSpawner`](https://docs.godotengine.org/en/stable/classes/class_multiplayerspawner.html) copies new nodes to the clients. Register each scene with `add_spawnable_scene()`. A `spawn_function` returns the node and does not add it to the tree. Set `spawn_limit` on each spawner that a client action can trigger. The default 0 means no limit.
- [`MultiplayerSynchronizer`](https://docs.godotengine.org/en/stable/classes/class_multiplayersynchronizer.html) copies properties from the authority to the others, never client input to the server. Use the on-change mode with a `delta_interval` for state that changes slowly, and each frame only for state that changes each frame. It cannot copy an `Object` or a `Resource`.
- For state that a player must not know, such as a hidden hand, set `public_visibility` to `false` first. Then show the node to single peers with `set_visibility_for(peer, true)`. With the default `true`, `set_visibility_for(peer, false)` has no effect, and every player receives the state. A filter from `add_visibility_filter()` that returns `false` also hides it. If you only hide it in the interface, a player can read it.
- `allow_object_decoding` stays `false`. Received objects can [run code](save-and-load.md#files-that-can-run-code), and each peer is untrusted.

## Verification And Proof

- Start a headless server and a client. Join, play and stop the server. The client handles `server_disconnected`.
- For each `"any_peer"` function, a test sends a wrong sender, an argument out of range, and an action on an entity of another player. The server state does not change.
- An RPC above its rate limit is not applied.
- A client without TLS, and a client that expects another hostname, cannot connect.
- `grep -rn --exclude-dir=addons '@rpc' --include='*.gd' .` shows the checks in each `"any_peer"` function, and no object parameter.
- `grep -rn --exclude-dir=addons 'allow_object_decoding' --include='*.gd' --include='*.tscn' .` prints nothing.
- A second client does not receive a hidden property.
- Each spawner has a `spawn_limit`.
- The [profiler](../operations/performance-and-profiling.md) shows acceptable bandwidth with a realistic number of players.
