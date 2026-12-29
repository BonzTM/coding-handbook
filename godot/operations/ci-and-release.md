# CI And Release

One gate script proves a commit. A tag turns the same commit into release files.

## Default Approach

[examplegame/verify.sh](../reference/examplegame/verify.sh) is the gate. It is in the root of the project. CI runs it and nothing else, so a CI failure always reproduces locally ([0004](../decisions/0004-one-gate-script-and-checksummed-engine.md)).

| Stage | Fails when |
|---|---|
| format, lint | `gdformat --check` or `gdlint` reports a first-party script |
| import | an asset fails to import, or a `.uid` or `.import` file is not in Git |
| scripts | a script does not compile or has an untyped declaration |
| balance | a generated `.tres` file differs from the workbook |
| test, full_disk | a test fails, GUT skips a file, or no test runs |
| export | a preset fails, the `.pck` is missing or too small, or it holds design, test or tool files |
| boot | the exported Linux game logs an error or does not print `<name> <version> ready` |

> **Warning.** The exit code of Godot is not a result. Import, GUT and export exit 0 after an asset fails, a script does not parse or a test file is skipped. The gate therefore also fails on an `ERROR:` line. Never add `-d` to a headless run: a runtime error then waits in the debugger, or exits 0 when stdin is closed.

The size of the exported executable proves nothing, because it is the engine template. The game is in the `.pck`.

## Set Up CI

The workflow comes with a [new project](../checklists/new-project.md). For an existing one, follow [set-up-ci-export.md](../recipes/set-up-ci-export.md).

- Check out with `lfs: true`. Without it the runner gets pointer files.
- Install the engine with `tools/install_godot.sh`. It checks each download against [pins.env](../reference/examplegame/tools/pins.env).
- Run on every pull request. An export that runs only on a tag breaks on release day.
- Follow the shared [release evidence](../../platform/operations.md#release-evidence) for action pins, permissions, timeouts and concurrency.

## Export Presets

- Commit `export_presets.cfg`. CI cannot export without it.
- Export each preset to its own directory: `build/<platform>/<game>.<ext>`. The release script makes one archive for each directory and names it after the directory.
- Exclude `test/*` and the test addon in each preset. `design/` and `tools/` hold a `.gdignore`, so Godot ignores them.
- Sensitive options go to `.godot/export_credentials.cfg`, which Git ignores. In CI, pass them as environment variables.
- Use a [dedicated server](https://docs.godotengine.org/en/stable/tutorials/export/exporting_projects.html) preset for a headless server. It leaves out visual resources.

## Move The Engine Pin

[pins.env](../reference/examplegame/tools/pins.env) is the only home of the engine version, the GUT version and the download checksums.

> **Warning.** Each [GUT release](https://github.com/bitwes/Gut) names one Godot minor. Check its table before you move the engine.

1. Read the [upgrade page](https://docs.godotengine.org/en/stable/tutorials/migrating/index.html) of each minor that you cross.
2. Set the version. Copy both checksums from `SHA512-SUMS.txt` on the release page.
3. Set the GUT release for that minor, then run `tools/install_gut.sh`.
4. Open the project once in the new editor. Commit the changed `.import` and scene files alone.
5. Run `./verify.sh`. Record a minor upgrade in an ADR. A patch upgrade needs none.

Take patch releases promptly. A minor is supported "until the next stable version is released and has [received its first patch update](https://docs.godotengine.org/en/stable/about/release_policy.html)".

## Release

1. Set `config/version` in `project.godot`. Update the changelog.
2. Push the tag `v<MAJOR>.<MINOR>.<PATCH>` on a commit that passed CI.
3. The [release workflow](../templates/github-workflows-release.yml) runs the gate, then `tools/package_release.sh`. The script stops when the tag and `config/version` differ.
4. The draft release holds `<game>-<version>-<platform>.zip`, `sbom.cdx.json`, `SHA256SUMS` and the attestations.
5. Start each platform build on that platform. Complete [release.md](../checklists/release.md). Then publish the draft or upload the same archives to the store.

Never ship a build that a person exported from the editor, and never ship `--export-debug`.

The license of Godot [requires its text in the game](https://docs.godotengine.org/en/stable/about/complying_with_licenses.html). Show `Engine.get_license_text()` and `Engine.get_copyright_info()` on a credits screen, plus the notices of each asset.

## Signing

| Platform | Without a signature | Export variables |
|---|---|---|
| [Windows](https://docs.godotengine.org/en/stable/tutorials/export/exporting_for_windows.html) | [SmartScreen](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation) can warn the player | `GODOT_WINDOWS_CODESIGN_IDENTITY_TYPE`, `GODOT_WINDOWS_CODESIGN_IDENTITY`, `GODOT_WINDOWS_CODESIGN_PASSWORD`. Linux needs `osslsigncode` |
| [macOS](https://docs.godotengine.org/en/stable/tutorials/export/exporting_for_macos.html) | Gatekeeper blocks a download from the web | certificate and notarization options. Linux needs `rcodesign` |
| [Android](https://docs.godotengine.org/en/stable/tutorials/export/exporting_for_android.html) | it [cannot be installed](https://developer.android.com/studio/publish/app-signing) | `GODOT_ANDROID_KEYSTORE_RELEASE_PATH`, `_USER`, `_PASSWORD` |
| iOS | it cannot be installed | needs a macOS runner with Xcode |

Record in an ADR which platforms ship unsigned and why. Keep keys in the CI secret store. A key in the repository, a preset or a log is an [incident](../../platform/process/incident-response.md): revoke it.

## Per-Platform Concerns

- **Windows:** new projects use Direct3D 12. The Shader Baker on a Linux runner bakes shaders ["for Vulkan only"](https://docs.godotengine.org/en/stable/tutorials/performance/pipeline_compilations.html). Export the Windows build on a Windows runner if you need baked shaders.
- **Web:** a [C# project](../foundations/gdscript-vs-csharp.md) cannot export to the web.
- **Mobile:** textures need ETC2 or ASTC, so mobile presets have their own import output.
- **Text:** emoji, CJK, Thai, Khmer, Lao and Burmese need the ICU data option in the preset. Check them in the exported build ([localization.md](../systems/localization.md)).

## Verification And Proof

- `./verify.sh` prints `verify: passed` from a clean clone.
- A pull request with a type error turns CI red.
- `sha256sum --check SHA256SUMS` passes on the downloaded release.
- `gh attestation verify <archive> --repo <owner>/<repo>` passes, where attestations are available.
- Each artifact starts on its platform and shows the version of the tag.
