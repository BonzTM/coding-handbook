# Asset Pipeline

An import setting changes the shipped asset. Commit it and review it like code.

## Default Approach

### Import Settings

- Commit each `.import` file with its asset. The [import documentation](https://docs.godotengine.org/en/stable/tutorials/assets_pipeline/import_process.html) says that it contains "important metadata". Without it, teammates and CI import the asset differently. The compiled cache in `.godot/imported/` stays out of Git.
- Change a setting in the Import dock and select **Reimport** before you select another file. Otherwise the change is lost. With several files selected, only the checked parameters apply.
- Do not edit a `.import` file by hand without a reimport. The file then claims settings that the cached asset does not have.
- Set the project defaults before assets accumulate: **Import Defaults** in Project Settings for each type, **Preset...** in the Import dock for named sets. `project.godot` stores these defaults, so review them like any setting. A pixel-art project sets lossless compression and no filtering on the first day. A later change rewrites every `.import` file. Commit it alone, apart from feature work.
- Godot imports every `.csv` file as a translation, and the export then lacks the original. Other data becomes a [generated `.tres` file](resources-and-data.md#numbers-from-the-balance-workbook).
- A directory without game content, such as source art, gets a [`.gdignore`](project-setup.md#layout).

### Texture Compression

Choose the mode by [where the texture renders](https://docs.godotengine.org/en/stable/tutorials/assets_pipeline/importing_images.html).

| Mode | Use for | Cost |
|---|---|---|
| Lossless | 2D. Required for pixel art | much video memory: about 85 MiB for 4096×4096, against 21 MiB for VRAM Compressed |
| Lossy | large 2D images, when disk size matters | artifacts, and as much video memory as Lossless |
| VRAM Compressed | 3D, except pixel art | "noticeable artifacts" in 2D |
| VRAM Uncompressed | raw floating-point data only | the most memory |
| Basis Universal | smaller files with the memory cost of VRAM Compressed | lower quality, slow import, no float formats |

Turn mipmaps on in 3D, where they prevent grain at a distance. Leave them off in 2D unless they visibly help. Mobile needs ETC2 or ASTC and desktop S3TC, so a [mobile preset](../operations/ci-and-release.md#per-platform-concerns) has its own import output.

### Audio Format

The [import guide](https://docs.godotengine.org/en/stable/tutorials/assets_pipeline/importing_audio_samples.html) recommends:

| Format | Use for | Reason |
|---|---|---|
| WAV | short, repeated effects | cheap to decode: "hundreds of simultaneous voices in this format are fine". Large files. Keep the default Quite OK Audio compression. IMA ADPCM is worse in size and quality |
| Ogg Vorbis | music, speech, long effects | small files, expensive to decode. Play one or two at a time |
| MP3 | mobile and web, when the CPU is limited | cheaper to decode than Ogg Vorbis |

WAV loops forward, backward or ping-pong between two points. Ogg Vorbis and MP3 loop forward only, from **Loop Offset** to the end or to the last beat. A lead-in works in all three formats. [audio.md](../systems/audio.md) owns playback.

### Models

- Exchange models as [glTF 2.0](https://docs.godotengine.org/en/stable/tutorials/assets_pipeline/importing_3d_scenes/available_formats.html), `.glb`. It has the most complete import. FBX works through ufbx. OBJ has no skeletons and no PBR materials. Collada is limited.
- A committed `.blend` file needs Blender on each developer machine and each CI runner. That is a decision for an ADR.
- Never edit an imported scene. The next import removes the edit. Create a **New Inherited Scene**, and add scripts, collision and signals there. In it, "nodes from the base scene can't be removed, but additional nodes [can be added anywhere](https://docs.godotengine.org/en/stable/tutorials/assets_pipeline/importing_3d_scenes/import_configuration.html)". The artist can then export the model again.
- Change single meshes and materials in **Advanced Import Settings**. Extract materials and textures to files, so that each has its own settings and diff.

## Verification And Proof

```bash
./verify.sh import                    # no ERROR line, no untracked .import or .uid file
git status --porcelain '*.import'     # prints nothing after the import
```

- In review, compare `compress/mode` in each changed `.import` file with the table.
- Each customized model is an inherited scene.
