# APT packaging for Vox + Axis

**Status: not published.** `apt-get install vox` cannot resolve a package until
a signed repository is hosted and the user has added its source list. The
`.deb` build in `.github/workflows/release-installers.yml` is the binary input;
this directory holds the operator-facing repo layout once that publish path is
authorized.

## Intended end-user flow (once hosted)

```bash
# One-time repository setup (example host — replace when live)
curl -fsSL https://apt.voxlang.org/vox-archive-keyring.gpg \
  | sudo tee /usr/share/keyrings/vox-archive-keyring.gpg >/dev/null
echo "deb [signed-by=/usr/share/keyrings/vox-archive-keyring.gpg] https://apt.voxlang.org stable main" \
  | sudo tee /etc/apt/sources.list.d/vox.list
sudo apt-get update
sudo apt-get install vox
```

The `vox` package should ship:

- `/usr/bin/vox` (CLI with `gui` / `axis` subcommands)
- `/usr/bin/vox-gui` (or a path discovered by `vox gui`)
- `/usr/share/applications/org.vox-foundation.gui.desktop`
- hicolor icons under `/usr/share/icons/hicolor/`
- runtime Depends for WebKitGTK / related Tauri system libs

Until the repo is live, the supported bootstrap remains:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://voxlang.org/voxup | sh
```

## Local `.deb` smoke (CI artifact)

```bash
# After release-installers produces installer-linux-deb
sudo apt-get install -y ./vox_*.deb
vox --version
vox axis --help   # once gui feature ships in the packaged binary
```
