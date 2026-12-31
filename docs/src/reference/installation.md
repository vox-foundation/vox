---
title: "Installing Vox"
description: "The single canonical guide to installing the Vox CLI, Axis desktop app, and toolchain on macOS, Linux, or Windows, and what each install path actually does today."
category: "Getting Started"
status: "current"
training_eligible: true
schema_type: "TechArticle"
code_anchors:
  - "crates/vox-cli/src/utils/install_policy/mod.rs"
  - "crates/vox-cli/src/commands/lsp.rs"
  - "crates/vox-ml-cli/src/lib.rs"
  - "crates/vox-lsp/src/lib.rs"
  - "contracts/cli/command-registry.yaml"
---

# Installing Vox

This is the **canonical** installation page. Every other install snippet in the
repository is one command plus a link back here.

Vox is pre-1.0 (workspace version 0.6.0). **The path that works today is
`cargo install` from a checkout.** `voxup` is the intended rustup-style
installer that places both the CLI and Axis (desktop). **Published GitHub
Releases are still required** before the one-liner works end-to-end — see
[Packaging status](#packaging-status).

## Quick install (from source)

**Prerequisites:** Rust **1.98.1** (`rust-toolchain.toml`; workspace
`rust-version` is 1.96), Node.js >= 18 (frontend scaffolding), pnpm >= 9, and a C compiler
(gcc / clang / MSVC).

```bash
git clone https://github.com/vox-foundation/vox.git
cd vox
cargo install --locked --path crates/vox-cli
vox doctor
```

Always pass `--locked`: it installs against the workspace `Cargo.lock`. This
exact argument vector is the `CARGO_INSTALL_CLI_FROM_SOURCE` constant in
`crates/vox-cli/src/utils/install_policy/mod.rs`.

Restart your terminal if `vox` is not on `PATH`, then verify:

```bash
vox --version
```

`cargo install` puts `vox` on your Cargo bin path (`~/.cargo/bin` by default).

## Planned: voxup (not working end-to-end)

When a **published** (non-draft) GitHub Release exists, `voxup` is the intended
one-liner (`https://voxlang.org/voxup` on macOS/Linux and
`https://voxlang.org/voxup.ps1` on Windows are live and Playwright-verified on
`voxlang.org`). Until the first non-draft GitHub Release tag is promoted
(`voxup` intentionally skips draft releases that CI creates), install from
source with `cargo install` above.

The live `/voxup` and `/voxup.ps1` endpoints serve the in-repo bootstrap scripts
directly (no arguments, no flags):

```bash
sh scripts/install.sh        # macOS / Linux
.\scripts\install.ps1        # Windows (PowerShell)
```

`docs-astro/public/voxup` and `docs-astro/public/voxup.ps1` must stay
byte-identical to `scripts/install.sh` and `scripts/install.ps1` (enforced by
`documented_install_urls_are_served`). Edit one, copy to the other in the same
commit.

What the script will do once releases exist:

1. Detect your platform and map it to a release target
   (`x86_64-unknown-linux-gnu`, `x86_64-apple-darwin`, `aarch64-apple-darwin`,
   `x86_64-pc-windows-msvc`). aarch64 Linux has no release asset and the script
   tells you to build from source.
2. Query the GitHub Releases API for the newest **published** release of
   `vox-foundation/vox` (drafts are skipped).
3. Download `voxup-<tag>-<target>.tar.gz` and `checksums.txt`, and verify
   SHA-256.
4. Extract and run `voxup install default`.

Targets and artifact layout: [binary release contract](../ci/binary-release-contract.md).

When that path works, `voxup install default` (what the bootstrap runs) installs:

| Path | Contents |
|---|---|
| `~/.vox/bin/vox` | The Vox CLI (real binary from the release archive), including `vox gui` / `vox axis` |
| `~/.vox/bin/vox-orchestrator-d` | The background program that answers the MCP tool calls of `vox mcp`; it comes in the `vox` archive |
| `~/.vox/bin/vox-lsp` | The standalone Language Server Protocol binary — `vox lsp` and editor integrations (e.g. the VS Code extension) spawn this from `PATH` |
| `~/.vox/bin/vox-gui` | Axis desktop binary (from the separate `axis-<tag>-<target>` archive) |
| `~/Applications/Vox.app` (macOS) | Native app bundle for Spotlight / Launchpad (when the axis archive includes it) |
| `~/.local/share/applications/org.vox-foundation.gui.desktop` (Linux) | XDG desktop entry with the product icon name |
| Start Menu → **Axis** (Windows) | Indexed shortcut created by the installer |
| `~/.vox/bin/voxup` | The installer binary (used by `voxup update`) |
| `~/.vox/desktop/provenance.json` | Paths the installer owns and may remove on `voxup uninstall` |
| `~/.vox/toolchains/vox-<version>/` | Versioned toolchain directory |
| `~/.vox/toolchains/active` | Active version number (plain text) |

`~/.vox/bin` is appended to your shell `PATH`. Update with `voxup update` once
a newer published release exists.

Launch Axis after install:

```bash
vox gui
# or
vox axis
```

The `minimal` tier stays headless (no Axis). The `full` tier includes Axis plus ML binaries.

## Opening unsigned downloads

Vox builds are not signed with a paid Apple or Microsoft certificate. The
`voxup` one-liner avoids most warnings because files it fetches are not marked
as browser downloads. If you download from the Releases page yourself:

- **macOS:** open the file once, then choose **System Settings > Privacy &
  Security > Open Anyway**. In a terminal, `xattr -dr com.apple.quarantine
  <file or app>` does the same.
- **Windows:** on "Windows protected your PC", choose **More info > Run
  anyway**, or run `Unblock-File <file>` in PowerShell first.

To check a file came from this repository's CI, compare it with `checksums.txt`,
or run `gh attestation verify <file> -R vox-foundation/vox`.

## Building from source (development)

For a development build without installing:

```bash
cargo build -p vox-cli
```

### Installing voxup itself from source

```bash
cargo install --locked --path crates/voxup
voxup install default
```

## Beyond the CLI

`cargo install --locked --path crates/vox-cli` installs the **CLI** (with the
`gui` feature on by default so `vox gui` / `vox axis` parse). It does **not**
build Axis itself — that is `cargo build -p vox-gui` (needs Node, pnpm, and
platform webview deps) or a `voxup` install that fetches the axis archive.

`vox doctor` will keep reporting optional components as missing until you add
them — see [`CONTRIBUTING.md`](https://github.com/vox-foundation/vox/blob/main/CONTRIBUTING.md)
for the full table.

The one that is easy to get wrong:

```bash
cargo install --locked --path crates/vox-ml-cli --features populi
```

`populi` is a **non-default** feature of `vox-ml-cli`. A bare
`cargo install --path crates/vox-ml-cli` compiles the default `mens-base`
feature set and yields a binary with no mesh transport, so `vox populi` cannot
serve. The path and required feature are recorded as
`SOURCE_INSTALL_ML_CLI_REL_PATH` and `CARGO_INSTALL_ML_CLI_FROM_SOURCE` in
`crates/vox-cli/src/utils/install_policy/mod.rs`.

### The Language Server (`vox lsp`)

`vox lsp` (`crates/vox-cli/src/commands/lsp.rs`) does **not** run the language
server in-process — it spawns a separate `vox-lsp` binary from `PATH` and
proxies its stdio. `cargo install --locked --path crates/vox-cli` does **not**
build or install `vox-lsp`; you must install it separately:

```bash
cargo install --locked --path crates/vox-lsp
```

Once published releases exist, `voxup`'s `default` and `full` tiers install
`vox-lsp` alongside `vox` automatically (see the [Packaging status](#packaging-status)
table above for why the one-liner doesn't work yet). The VS Code extension
(`apps/editor/vox-vscode`) defaults to `cargo run -p vox-lsp --release --` in
a dev checkout, or a custom `vox.lsp.serverPath` setting pointing at an
installed `vox-lsp` binary.

## Packaging status

| Channel | Status today |
|---|---|
| `cargo install --locked --path crates/vox-cli` | **Working.** Requires a checkout and a Rust toolchain. `vox gui` / `vox axis` parse; Axis binary still needs a separate GUI build or release archive. |
| `voxup` one-liner (`https://voxlang.org/voxup`, `/voxup.ps1`) | **Implemented in-repo.** Needs a **published** (non-draft) GitHub Release that includes both the CLI archive and `axis-<tag>-<target>` desktop archive. |
| GitHub Release archives | **Draft-only today.** CI builds CLI + GUI/axis portable archives; promotion to a public release is manual. |
| Homebrew | **Not published yet.** Tap `vox-foundation/homebrew-vox` is filled by `.github/workflows/release-homebrew.yml` on a stable release (needs `HOMEBREW_TAP_TOKEN`); install with the fully-qualified `brew install vox-foundation/vox/vox` (a bare `vox` is a music-player cask). No Axis cask. See `Formula/README.md`. |
| WinGet | **Not published.** Manifests are rendered from the published MSI by `.github/workflows/release-winget.yml` (templates in `packaging/winget/templates/`); the first submission to winget-pkgs is manual, see `packaging/winget/README.md`. |
| APT | **Not published.** Needs a signed repo; operator notes in `packaging/apt/README.md`. A local `.deb` can be built in CI but is not an `apt-get install vox` source by itself. |

Do not tell users that `brew install vox`, `winget install VoxFoundation.Vox`, or
`apt-get install vox` are live until those channels actually publish. Prefer the
fully-qualified Homebrew names and the `voxup` bootstrap once releases exist.

## Verify your environment

```bash
vox doctor
```

| Check | Required? | How to fix |
|---|---|---|
| Rust 1.98.1 (`rust-toolchain.toml`; workspace `rust-version` is 1.96) | Yes | [rustup.rs](https://rustup.rs) |
| Node.js >= 18 | Optional | [nodejs.org](https://nodejs.org) |
| pnpm >= 9 | Optional | [pnpm.io](https://pnpm.io) |
| Git | Yes | [git-scm.com](https://git-scm.com) |
| C compiler (MSVC / gcc / clang) | Yes | Platform-specific, see below |
| clang / LLVM | Optional | The workspace patches **`aegis`** with **`pure-rust`** defaults, so a typical Windows + MSVC build does **not** need `clang-cl` for Turso. Install LLVM only if you hit a toolchain that still expects native crypto builds. |
| Google AI Studio key | Recommended | Free at [aistudio.google.com/apikey](https://aistudio.google.com/apikey) |
| OpenRouter key | Optional | [openrouter.ai/keys](https://openrouter.ai/keys) |
| Ollama | Optional | [ollama.com](https://ollama.com) |
| VoxDB directory writable | Yes | `~/.vox/` must exist and be writable |

Example output:

```text
  ✓  Rust / Cargo              cargo 1.98.1
  ✓  Node.js                   v20.11.0 (>= v18)
  ✓  pnpm                      v9.1.0 (>= v9)
  ✓  Git                       git version 2.44.0
  ✓  C Compiler                MSVC Build Tools found
  ✓  Google AI Studio Key      configured (free Gemini models available)
  ○  OpenRouter Key (optional) not configured
  ○  Ollama Local (optional)   not running
  ✓  VoxDB directory           C:\Users\you\.vox (writable)

  ✓ All checks passed — you're ready to build with Vox!
```

## AI provider keys

Vox uses a three-layer model cascade — you get free AI with just a Google
account.

### Layer 1: Google AI Studio (free, primary)

No credit card required. Provides Gemini 2.5 Flash, Flash-Lite, and Pro.

```bash
export GEMINI_API_KEY=YOUR_KEY
```

### Layer 2: OpenRouter (optional)

A free key unlocks dozens of `:free` models; a paid key unlocks frontier models.

```bash
export OPENROUTER_API_KEY=YOUR_KEY
```

### Layer 3: Ollama (optional, local)

Zero-auth local inference. Install Ollama, pull a model, and Vox auto-detects it
on `localhost:11434`.

```bash
ollama pull llama3.2
```

## Docker

```bash
# Build from source
docker build -t vox .

# Optional: image with `vox populi` (HTTP control plane)
docker build -t vox:mens --build-arg VOX_CLI_FEATURES=mens .

# Run MCP server
docker run -e GEMINI_API_KEY=... -p 3000:3000 vox

# MCP + in-container mens sidecar (background `vox populi serve` on 9847)
docker run -e VOX_MESH_MESH_SIDECAR=1 -e GEMINI_API_KEY=... -p 3000:3000 -p 9847:9847 vox:mens

# Full stack with docker compose
cp .env.example .env  # fill in GEMINI_API_KEY
docker compose up
```

An example multi-service mesh compose file lives at `examples/mesh-compose.yml`.

## Platform notes

### Windows

- **MSVC (C++):** `winget install -e --id Microsoft.VisualStudio.2022.BuildTools`
  (include the **Desktop development with C++** workload when prompted).
- **clang-cl (Turso / aegis):** `winget install -e --id LLVM.LLVM` so
  `clang-cl.exe` is on `PATH` (usually `C:\Program Files\LLVM\bin`). Only needed
  if a native crypto build is required.
- **WSL:** running `sh scripts/install.sh` inside WSL avoids MSVC / clang-cl
  friction for some workflows.

### macOS

- **C compiler:** `xcode-select --install` (ships `clang`).
- **Turso:** usually satisfied by the Xcode Command Line Tools; if `aegis` still
  fails, `brew install llvm` and follow Homebrew's `PATH` notes.

### Linux

- **C compiler:** `sudo apt-get install build-essential` (Debian / Ubuntu).
- **clang (recommended for Turso):** `sudo apt-get install clang`.

## Live Reference (Auto-Synced)

<!-- openwiki:auto:start id="crate-overview:vox-cli" -->
- **Crate:** `vox-cli` · **Layer:** `L5` · **Kind:** `binary` · **Manifest:** [`crates/vox-cli/Cargo.toml`](../../../crates/vox-cli/Cargo.toml) · **API:** [`vox-cli`](../api/vox-cli.generated.md)
- **Description:** Vox command-line interface: compile, run, bundle, and workspace diagnostics.

| Kind | Symbol | Source Anchor |
|---|---|---|
| `enum` | `CompletionShell` | [`crates/vox-cli/src/lib.rs#L93-L102`](../../../crates/vox-cli/src/lib.rs#L93-L102) |
| `struct` | `VoxCliRoot` | [`crates/vox-cli/src/lib.rs#L128-L135`](../../../crates/vox-cli/src/lib.rs#L128-L135) |
| `enum` | `Cli` | [`crates/vox-cli/src/lib.rs#L140`](../../../crates/vox-cli/src/lib.rs#L140) |
| `fn` | `init_telemetry_sinks` | [`crates/vox-cli/src/lib.rs#L832-L835`](../../../crates/vox-cli/src/lib.rs#L832-L835) |
| `fn` | `run_vox_cli` | [`crates/vox-cli/src/lib.rs#L966-L969`](../../../crates/vox-cli/src/lib.rs#L966-L969) |
| `fn` | `run_vox_cli_from_parsed` | [`crates/vox-cli/src/lib.rs#L973-L1002`](../../../crates/vox-cli/src/lib.rs#L973-L1002) |
<!-- openwiki:auto:end -->
