# WinGet package `VoxFoundation.Vox`

No manifest is committed: an installer manifest needs the SHA256 of the real,
published MSI, so `templates/*.in` hold the static fields and
`.github/workflows/release-winget.yml` renders them from the release asset
(`vox-cli-<version>-x86_64.msi`, built by `cargo wix` in `release-installers.yml`).

## What the workflow does (stable, published releases only)

1. Fails closed on a draft or prerelease, a missing MSI, or a zero/malformed hash.
2. Renders the three manifests, checks `InstallerUrl` ends in the hashed asset name,
   and validates them against the winget manifest schema 1.12.0 (`check-jsonschema`).
   Rendered manifests are uploaded as artifact `winget-manifests-<tag>`.
3. If `VoxFoundation.Vox` is already in microsoft/winget-pkgs, runs
   `winget-releaser` (pinned by commit SHA) to open the update PR. If not, it stops
   with a warning in the run summary; it never calls the action.

Not verified: that `winget validate`, `winget install`, or the MSI install/PATH
behaviour work on Windows. Nothing here ran on Windows; the checks above are
offline schema validation plus the render logic run on Linux/macOS.

## First submission (owner, manual, once)

Prereqs: the release is published (not draft), a Windows machine with
`winget` and `wingetcreate`, and your GitHub account logged in to `wingetcreate`.

    winget install Microsoft.WingetCreate
    wingetcreate new https://github.com/vox-foundation/vox/releases/download/v0.7.0/vox-cli-0.7.0-x86_64.msi

Use identifier `VoxFoundation.Vox`; wingetcreate computes SHA256 and ProductCode.
Alternatively download artifact `winget-manifests-v0.7.0` from the workflow run,
run `winget validate --manifest <dir>` and `winget install --manifest <dir>` on
Windows, then copy the files to `manifests/v/VoxFoundation/Vox/0.7.0/` in a fork
of microsoft/winget-pkgs and open a PR. Microsoft reviews it; after it merges,
later versions are automatic.

## One-time setup for automatic updates

- Fork `microsoft/winget-pkgs` into the `fork-user` account set in the workflow.
- Repo secret `WINGET_PAT`: classic PAT with `public_repo`, owned by the fork's account.
  (Fine-grained tokens are not supported by the action.)
