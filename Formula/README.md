# Homebrew

The tap is `vox-foundation/homebrew-vox`. Its formulae (`vox-minimal`, `vox`, `vox-full`,
one per install tier) are generated from a release's `checksums.txt` by
`packaging/homebrew/render.rb` (the only generator; template `formula.rb.erb`, tests
`render_test.rb`) and pushed by `.github/workflows/release-homebrew.yml` for stable,
published `vX.Y.Z` releases. User-facing text lives in `packaging/homebrew/README.tap.md`.

There is no Axis cask. A formula cannot install an app into `/Applications`, and nothing
builds or publishes a cask archive, so none is claimed.

The old `voxlang` formula and the `vox ci package-manifests` Homebrew renderer were
removed; the tap maps `voxlang` to `vox` with `formula_renames.json`.

## Status: not yet live

The workflow has never run against a real stable release (the only release, `v0.7.0-rc.2`,
is a draft with no per-binary archives and no `checksums.txt`). Needs `HOMEBREW_TAP_TOKEN`
(fine-grained PAT, only `vox-foundation/homebrew-vox`, Contents read and write); the
workflow's first step fails with that message if it is absent.

## What has been verified

Locally, Homebrew 7.0.21, macOS arm64, 2026-12-11, with formulae rendered by `render.rb`
for `v0.7.0` against `file://` archives with the real asset names but **stub shell-script
binaries** and a throwaway `brew tap-new --no-git` tap:

| Step | Result |
|---|---|
| `ruby packaging/homebrew/render_test.rb` | 3 runs, 15 assertions, 0 failures |
| `brew style` (3 formulae) | no offenses |
| `brew audit --strict --new` (3 formulae) | exit 0, no output |
| `brew install` / `brew test` / `brew uninstall` for each of the three | all exit 0 |
| installing `vox-full` while `vox` is installed | brew refuses with its unlink/conflict message |

Not verified: anything against real release assets or the real tap; Linux; the
Gatekeeper/quarantine behaviour of real ad-hoc signed macOS binaries under `brew install`;
the `brew trust` requirement. The workflow repeats the style/audit/install/test steps on a
macOS runner against the real public assets before it pushes to the tap.
