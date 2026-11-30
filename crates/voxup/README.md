# voxup

Hermetic toolchain installer and multiplexer for Vox — modelled after `rustup`.

## Install

```sh
curl --proto '=https' --tlsv1.2 -sSf https://voxlang.org/voxup | sh
```

Windows, source builds, and everything else:
see the Vox documentation at https://voxlang.org.

## What `voxup install` does

1. Queries the GitHub Releases API for the latest `v*` tag on `vox-foundation/vox`.
2. Downloads the correct CLI archive for your platform (e.g. `vox-v0.7.0-aarch64-apple-darwin.tar.gz`).
3. Verifies SHA-256 against `checksums.txt` from the same release.
4. Extracts to `~/.vox/toolchains/vox-<version>/`.
5. Places tier binaries under `~/.vox/bin/` (and hard-links `vox` into `~/.cargo/bin/vox`).
6. For `default` / `full` tiers: downloads the matching `axis-<tag>-<target>` desktop archive, installs `vox-gui` next to `vox`, and registers a native launcher (macOS `~/Applications/Vox.app`, Linux `.desktop`, Windows Start Menu **Axis**).
7. Appends `~/.vox/bin` to `$PATH` in your shell profile.

After install: `vox gui` or `vox axis` launches Axis.

## Commands

| Command | Purpose |
|---|---|
| `voxup install [profile]` | Download and install the latest stable Vox CLI |
| `voxup update` | Upgrade to the latest release if a newer one exists |
| `voxup proxy -- <args…>` | Run `vox` with hermetic `PATH` prepended |

## Related

- `vox doctor` — post-install environment check
- Stable channel manifest SSOT: `contracts/channels/stable.toml`
