# Handoff Checklist

Both owners go through [handoff.md](../../platform/process/handoff.md) first. This list adds what is specific to a Godot game. "I must ask the previous owner" is an open item.

## Engine And Assets

- [ ] The machines of both owners and CI use the version in `tools/pins.env`, with the matching export templates. The new owner knows whether the project uses the standard or the .NET editor.
- [ ] It is agreed who watches for new Godot releases and security advisories, and who decides on an upgrade.
- [ ] On the new owner's clone, Git LFS works, the pinned editor creates `.godot/` again, and the main scene runs.
- [ ] Each addon has a source, a version and a license, and each local change to one has an ADR.
- [ ] For each binary asset, the new owner can answer: "Are we allowed to ship this?"

## Stores And Signing

- [ ] The new owner has the signing keys and the way to recover them, **before** the outgoing owner loses the ability to issue them again. This is the most important item of the transfer.
- [ ] Store pages, web hosting, and the accounts for crash reports and analytics belong to the new owner.
- [ ] The secrets for the export are only in `.godot/export_credentials.cfg` and in CI. The ones that the outgoing owner knew are replaced.
- [ ] The new owner knows where each build ships, what starts a release, and how long an urgent fix takes until players have it.

## Knowledge

The outgoing owner explains these. The new owner can answer them alone:

- [ ] What is the main scene, and how does the tree get from the start to gameplay?
- [ ] Which autoloads exist, what does each own, and why is it global?
- [ ] What is the save format, and which released versions must still load?
- [ ] Which input actions can a player change?
- [ ] Which languages ship, and where are the translation sources?
- [ ] Is there C#, and where is the border to GDScript?
- [ ] Which pillars limit new features ([design handoff](../../game-design/checklists/design-handoff.md))?

## Proof

The new owner does this alone, from a clean clone:

- [ ] `./verify.sh` passes.
- [ ] Each shipped preset exports, is signed, and starts on its platform.
- [ ] `git ls-files | grep -iE 'keystore|\.jks|\.p12|export_credentials'` prints nothing.
