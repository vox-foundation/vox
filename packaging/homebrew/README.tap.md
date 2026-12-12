# Homebrew tap for Vox

Prebuilt binaries from the [vox-foundation/vox](https://github.com/vox-foundation/vox)
GitHub releases (macOS arm64, macOS Intel, Linux x86_64). No bottles, no source build.

| Install | Tier | Binaries |
|---|---|---|
| `brew install vox-foundation/vox/vox-minimal` | minimal | `vox-langtool` |
| `brew install vox-foundation/vox/vox` | default (CLI) | `vox`, `vox-lsp` |
| `brew install vox-foundation/vox/vox-full` | full (CLI) | `vox`, `vox-lsp`, `vox-ml-cli`, `voxup` |

`vox` and `vox-full` conflict (same binaries); `vox-minimal` installs alongside either.
The Axis desktop app is not published through Homebrew (no cask); use the release archive
or `voxup`.

**Use the fully-qualified name.** A bare `brew install vox` resolves to the unrelated VOX
music-player cask in homebrew-cask.

If Homebrew 7 refuses to load the tap as untrusted, `brew trust --tap vox-foundation/vox`
is the command it provides for that. We have not exercised that path against this tap.

Formulae are generated and pushed by `.github/workflows/release-homebrew.yml` in the main
repo when a stable release is published (prereleases and drafts are refused); do not edit
them here. `voxlang`, the pre-0.7 formula name, is renamed to `vox` via `formula_renames.json`.
