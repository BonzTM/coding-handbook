# Audio

Each scene plays its own sounds through named buses. There is no global sound player.

## Default Approach

### Who Plays A Sound

- The scene that makes a sound owns its `AudioStreamPlayer`: a door owns its creak. With a global `Sound.play()`, ["there's no longer an easy way to find the source of a bug"](https://docs.godotengine.org/en/stable/tutorials/best_practices/autoloads_versus_regular_nodes.html), and one shared pool of players has the wrong size for each scene.
- The only audio autoload plays music and ambience, because they continue across scenes. It does nothing else.
- The parent starts a sound with a call. The `finished` signal reports the end. A looping sound never emits it.
- For overlapping copies of one sound, such as shots or steps, raise `max_polyphony`. Its default is 1, and above the limit the oldest sound stops. Do not build a pool of players.

### Buses

- Use `Master`, `Music`, `SFX` and `UI`. Add a bus only when a settings slider or a shared effect needs one. This layout is a convention of this handbook.
- Commit `default_bus_layout.tres`. Without it, the bus names exist on one machine only. Set mix levels and effects there, not in code, or the Audio panel shows a wrong mix.
- Set `bus` on every player. The default is `Master`, and the sliders for music and effects then do not reach the sound.
- Find a bus by name with [`AudioServer.get_bus_index()`](https://docs.godotengine.org/en/stable/classes/class_audioserver.html), never by number, because buses can move. It returns -1 for an unknown name. Check for that at start.
- Keep `Master` [below 0 dB](https://docs.godotengine.org/en/stable/tutorials/audio/audio_buses.html), or the mix clips. Balance single sounds with `volume_db` on the player. Bus volume belongs to the sliders.
- Put a shared effect, such as reverb, on a bus.

### Sound In The World

Use `AudioStreamPlayer` only for music and interface. A sound in the world uses [`AudioStreamPlayer2D` or `AudioStreamPlayer3D`](https://docs.godotengine.org/en/stable/tutorials/audio/audio_streams.html).

| [3D player](https://docs.godotengine.org/en/stable/classes/class_audiostreamplayer3d.html) property | Rule |
|---|---|
| `max_distance` | set it to the distance at which the sound matters. The default 0 means no limit, so each sound of the level is mixed everywhere |
| `unit_size` | tune the loudness over distance here. Default 10 |
| `attenuation_model` | keep inverse distance, unless one sound needs another model |
| `panning_strength` | keep 1.0. For a softer mix, change the project setting |
| `doppler_tracking` | off. Turn it on only for fast objects where players hear it |

Reverb zones of `Area3D` do not work on the web while the stream plays in Sample mode, the default there. Set those streams to Stream mode.

### Volume Settings

- A slider goes from 0.0 to 1.0 and calls `AudioServer.set_bus_volume_linear()`. A slider in decibels does almost nothing at the top and drops at the bottom, because decibels are logarithmic.
- Store one linear value for each bus in the [settings file](save-and-load.md). Never store decibels, because -80 looks like a damaged value.
- On load, a value outside 0.0 to 1.0 falls back to its default.
- Apply the volumes before the first sound plays.
- Mute with `AudioServer.set_bus_mute()`, and store it as its own value. If you write silence into the volume, unmuting has nothing to restore.

## Verification And Proof

- A test asserts a valid index for each bus name that the project uses.
- A test loads each scene and finds no player on `Master` outside a list of exceptions. Do not use `grep` for this. `bus` is on a different line from the node type.
- A test writes a volume, loads the settings again and compares the bus. It repeats this with a bad value.
- In the loudest scene, the `Master` meter stays below 0 dB.
- `git ls-files default_bus_layout.tres` prints the file.
