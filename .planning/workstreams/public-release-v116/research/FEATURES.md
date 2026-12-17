# Feature Landscape

**Domain:** Multi-variant developer-toolchain release distribution (Vox v0.6.0, first public release)
**Milestone:** v11.6 First Public Release
**Researched:** 2026-12-11
**Overall confidence:** MEDIUM-HIGH (repo facts verified by reading code; ecosystem patterns from prior knowledge plus spot-checked docs; items tagged LOW are unverified)

Scope: only the NEW capabilities this milestone adds. Existing voxup/plugin machinery is treated as the base and referenced as "Depends on".

## What already exists (verified in repo, 2026-12-11)

| Asset | State | Implication |
|-------|-------|-------------|
| `voxup` subcommands | `install <profile> [--tag] [--no-modify-path]`, `uninstall [--dry-run\|--apply]`, `rollback` (next-oldest), `update`, `proxy` | Rustup-style multiplexer already; version pin/list/`--ml` are the gaps |
| `voxup` verification | SHA-256 against `checksums.txt` from the same release (`download.rs`, `install.rs`) | Integrity only, no authenticity beyond TLS and GitHub |
| Asset-name mismatch | voxup requires `checksums.txt`; draft v9.8 holds `checksum.txt` | Real defect to verify and fix before any live install proof |
| `channel.rs` | Lists `/releases?per_page=20`, picks newest non-draft; `--tag` fetches a named prerelease | RC rehearsals (`v0.6.0-rc.N`) already supported by the client |
| Tier -> bundle | `profiles.v1.yaml`: tier maps 1:1 to a bundle (`vox-base`, `vox-fullstack`, `vox-dev`) | Tier and ML backend are orthogonal, but ML is currently only expressed as whole bundles (`vox-ml` = CUDA, `vox-ml-metal`) |
| Plugin hardware tags | `requires-tag` = `nvidia-gpu`, `metal`, `cpu-only`; `nvml-probe` plugin; selector picks MlBackend | GPU auto-detect largely exists; it needs wiring to `voxup`, not building |
| `mens-candle-cpu` | In no bundle; only a linux-x86_64 artifact | The "CPU" cell of the matrix is NOT uniform across OSes |
| First-party plugin versioning | Version and sha256 derive from the running host binary and that release's checksums; `load_code_plugin` refuses version mismatch | Host pin implies plugin pin. Independent plugin versions are not a thing in 0.6.0 |
| SBOM | SPDX via `anchore/sbom-action`, `continue-on-error`; CycloneDX step is commented out | SBOM can silently be absent from a release |
| Attestations / signatures | None in workflows | Greenfield |
| Release notes | `cliff.toml`, `release-prepare.yml` (git-cliff bump); policy says notes live in `docs/news/YYYY-MM-DD-vX.Y.Z-release.md` | Notes tooling exists; publishing it to site/feed is the gap |
| Docs site | `docs-astro/` reads version from `Cargo.toml`; `feed.xml.ts` RSS; `docs-freshness.mjs`; `tutorial-verify.vox`; `vox-drift-check`; generated CLI surface reference | Drift detection exists for source-vs-docs, not for released-binary-vs-docs |
| Versioned docs | None (single tree, ~930+ pages) | Starlight has no built-in versioning |

## Ecosystem reference points (what mature toolchains actually do)

| Tool | Pin / rollback | Variants | Self-update | Verification | Notable |
|------|---------------|----------|-------------|--------------|---------|
| rustup | `rustup toolchain install X`, `default`, `override`, project `rust-toolchain.toml` | Components/targets, not hardware | `rustup self update` | sha256 manifests over TLS, no user-facing signature | Per-project pin file is the gold standard; proxies dispatch |
| uv | `uv self update <ver>` (LOW: from third-party mirror), versioned installer URL `astral.sh/uv/<ver>/install.sh`, `required-version` | `--torch-backend auto` GPU detect (MEDIUM, from memory) | `uv self update` only for standalone-installer installs | sha256 per asset, GH attestations | Refuses self-update when installed via pip/brew |
| deno | `deno upgrade --version X`; no dedicated rollback command found, downgrade = upgrade to older | channels stable/rc/canary | `deno upgrade` | sha256 | Rollback is just "install older" |
| bun | Install script takes `bun-vX.Y.Z` | `baseline` (no-AVX2) builds, script auto-detects | `bun upgrade` | SHASUMS256.txt | CPU-feature variant auto-detected in script |
| ollama | Install script pins via env var (MEDIUM) | Separate ROCm tarball; script auto-detects GPU | Script re-run / app auto-update | Minimal | Large GPU libs are separate downloads, not in the base |
| zed | Channels stable/preview/nightly | Per-OS | In-app auto-update | OS code signing and notarization | Auto-update is on by default (a GUI-app norm, not CLI) |
| mise | `mise use tool@ver`, `.mise.toml` / `.tool-versions` | n/a | `mise self-update` | Checksums plus optional attestation/cosign verification (MEDIUM) | Lockfile with checksums |
| Tauri apps | Updater plugin against `latest.json` | Per-target bundles | In-app updater, REQUIRES a minisign-style signature (separate from OS signing) | Mandatory update signature | Two independent signing systems |

---

## Table Stakes

Missing any of these makes a first public release feel unfinished or unsafe.

### A. Version selection, pinning, rollback

| Feature | Why expected | Complexity | Depends on / notes |
|---------|--------------|------------|--------------------|
| `voxup install --version 0.6.0` (accept bare semver, not only `--tag v0.6.0`) | Every comparable tool accepts a plain version; `--tag` leaks release-engineering vocabulary | Low | `install.rs` `--tag`; map semver to `vX.Y.Z` |
| `voxup list` (installed toolchains) and `voxup default <ver>` (switch among installed) | Rollback is meaningless if the user cannot see or choose targets; current `rollback` only goes to "next-oldest" | Low-Med | `toolchains/` dir and `active` pointer in `home.rs` / `proxy.rs`; `prune_old_toolchains` runs after install, so verify the retention count keeps at least 1 prior toolchain |
| `voxup update` supports pre-release channel opt-in and a `--check` (no-install) mode | Users need to know before changing a toolchain | Low | `update.rs` (82 lines) compares `latest <= installed`; note a `0.6.0-rc.4` vs `0.6.0` semver ordering test |
| Stable per-version URLs (release assets keyed by tag; installer URL accepts version) | Reproducible CI installs: `curl ... | sh -s -- --version 0.6.0` | Low | `scripts/install.sh` / `install.ps1`; they currently resolve the release independently of voxup (see Pitfall in `channel.rs` comment), so keep the shell wrappers thin and delegate to voxup |
| RC rehearsal before final (`v0.6.0-rc.N` prerelease, then `v0.6.0`) | First release of a 6-workflow pipeline that has never published; an RC proves publish, install, uninstall end to end | Low (process) | `channel.rs` already handles prerelease by tag; `version-tag-guard.yml` must allow `vX.Y.Z-rc.N` |

### B. Variant selection (tier x ML backend x OS)

| Feature | Why expected | Complexity | Depends on / notes |
|---------|--------------|------------|--------------------|
| Single machine-readable **release manifest** attached to every release (`release-manifest.json`): per OS/arch asset name, size, sha256, kind (cli / axis / ml-plugin / msi / deb), tier membership, valid ML backends per target, min voxup version | The single enabler for voxup, the download page, docs snippets, Homebrew/Scoop/winget generation and release notes. rustup channel manifests and Tauri `latest.json` are the precedent. Without it, every consumer re-parses asset names (the bug class voxup already hit) | Med | New. Generated in the release workflow from `profiles.v1.yaml` + `catalog.toml` + actual built files; `distribution-parity.yml` becomes its validator |
| `voxup install <tier> --ml <none\|cpu\|metal\|cuda\|auto>` as an orthogonal flag | User decision 6 requires tier x ML as independent axes; today ML is smuggled in via bundles `vox-ml` / `vox-ml-metal` | Med | `install_plan.rs`, `profiles.rs`; resolves to plugin installs on top of the tier bundle via `install_from_catalog`; do not add new tiers |
| Valid-matrix enforcement (reject or hide impossible combos) | Metal only on macOS arm64; CUDA only where a CUDA artifact is built; `mens-candle-cpu` is linux-x86_64 only today; `nvml-probe` is NVIDIA only. Showing invalid cells is the top cause of broken first installs | Low-Med | Manifest declares valid `(os, arch, ml)` triples; voxup and the web page both read it |
| `--ml auto` using existing hardware tags, but **default is `none`** for `minimal` and `default` tiers | uv/ollama/bun all auto-detect; but silently downloading a large CUDA payload nobody asked for is hostile | Med | `requires-tag` selector, `nvml-probe`, `vox doctor` hardware probe; `auto` is the default only for `full` |
| `voxup install --plan` / dry-run printing what will download with sizes | Large variant payloads need informed consent | Low | `install_plan.rs` already exists (104 lines) |
| Explicit non-support messaging (e.g. "CUDA needs NVIDIA driver >= X; none found, installing CPU") | GPU installs fail at runtime, not install time; message at install time | Low-Med | CUDA toolkit-vs-driver compatibility range must be stated from what the hosted build used (LOW: needs phase-level research) |

### C. Self-update

| Feature | Why expected | Complexity | Depends on / notes |
|---------|--------------|------------|--------------------|
| `voxup update` (exists) refuses or redirects when the install is package-manager-managed (brew, scoop, winget, cargo) | uv and rustup only self-update installer-owned installs; otherwise two owners fight over one binary | Low-Med | Needs an "installed-by" marker written by install.sh/voxup and absent for brew/scoop/winget; formulas/manifests should not run voxup |
| Update is always explicit; no background daemon | CLI norm; also required by Vox telemetry-trust policy | Low | `docs/src/architecture/telemetry-trust-ssot.md`: any "update available" check made by `vox doctor` must be disclosed and disableable |
| Atomic swap and keep previous toolchain (rollback safety) | Failed update must not brick the install | Low | Already the toolchains/ model |
| Windows running-binary replacement works | `voxup.exe` replacing itself is a classic first-release failure | Med | `full` tier includes voxup in its binary list, so it self-replaces; test on a real Windows runner |

### D. Plugin install per bundle

| Feature | Why expected | Complexity | Depends on / notes |
|---------|--------------|------------|--------------------|
| Tier install pulls its bundle's plugins, host-version-locked | Already the design (`bundle:` xref, `FIRST_PARTY_PLUGIN_REPO`); the release must therefore contain every plugin asset for every bundle shipped | Med (release side), Low (client) | Plugin assets (`mens-candle-{core,cuda,metal}`, `oratio`, `nvml-probe`) must be in the same release. The failed `Build mens-candle-cuda plugin` job blocks the `vox-ml` bundle |
| Fail loudly if a bundle plugin asset is missing from the release | A silently partial install is worse than a failed one | Low | Manifest cross-check in `distribution-parity.yml` |
| `vox plugin list` shows installed bundle and plugin state | Users must see what the tier gave them | Low | Existing plugin host |

### E. Integrity, signing, SBOM, provenance

| Feature | Why expected | Complexity | Depends on / notes |
|---------|--------------|------------|--------------------|
| SHA-256 for every asset in one `checksums.txt` (name fixed to match voxup) | Universal | Low | Fix the `checksum.txt` vs `checksums.txt` mismatch first |
| macOS Developer ID + notarization + stapling; Windows Authenticode via Azure Trusted Signing | Without it Gatekeeper/SmartScreen blocks first launch; user decision 5 | High (accounts are user-only) | Individual Azure signing is US/Canada only and the action is Windows-runner only (checked Azure docs); Apple enrollment is user-only. Verify with `codesign --verify`, `spctl -a`, `xcrun stapler validate`, `signtool verify /pa` on the real artifacts |
| SBOM attached to every release, and its absence **fails** the release gate | SPDX step is `continue-on-error` today, so a first release could ship without one | Low | `release-binaries.yml` line ~476; keep SPDX, un-comment or drop the CycloneDX stub, do not do both |
| Verification instructions on the download page and in the release notes (`sha256sum -c`, `gh attestation verify`) | A checksum nobody is told to check is decoration | Low | Generated from the manifest |

### F. Download page (auto-updating)

| Feature | Why expected | Complexity | Depends on / notes |
|---------|--------------|------------|--------------------|
| Static render at build time from the release manifest, triggered by `release: published` | Works without JS, no GitHub rate limits, no third-party call from the visitor's browser (telemetry-trust) | Med | `docs-deploy.yml`; sibling `../voxlang.org` sync and Cloudflare deploy (`CF_*` secrets exist) |
| OS/arch auto-detect with manual override; one copy-button command per channel (curl, irm, brew, scoop, winget, cargo binstall, docker) | Matches uv/bun/deno pages | Low-Med | Small client script; commands generated from manifest, never hardcoded |
| Tier x ML selector showing only valid combos, with sizes | User decision 6 | Med | Manifest valid-matrix |
| "All versions" list with prerelease toggle, links to notes and checksums | Decision 6 ("older versions selectable") | Low-Med | Manifest per release; index of manifests built from the Releases listing at deploy time |
| Stable short install URLs on the site (`voxlang.org/install.sh`, `/install.ps1`) | rustup.rs / astral.sh pattern; shorter than raw GitHub URLs; lets the site pin versions | Low | Cloudflare Pages static files generated at deploy |
| Page must not show a draft or unverified release | A page that lists v9.8-style drafts is the failure mode already present | Low | Only list published, non-draft, manifest-bearing releases |

### G. Versioned docs and drift

| Feature | Why expected | Complexity | Depends on / notes |
|---------|--------------|------------|--------------------|
| Docs show the version they describe (badge from manifest) and install snippets generated from manifest | User decisions 7-8 | Low-Med | `astro.config.mjs` already reads `Cargo.toml` version; swap to manifest/latest-release for install blocks |
| "You are reading docs for X; latest is Y" banner when not on latest | Minimum viable version awareness | Low | Banner component exists in `docs-astro/src/components/Banner.astro` |
| Post-release drift gate: install the PUBLISHED binary, regenerate command surface, run `tutorial-verify.vox` and `vox-drift-check` against it, fail if docs reference missing commands/flags | User decision 8; doubles as the "live install" proof | Med | `tutorial-verify.vox` already has `install=pass`; `vox ci command-sync` generated references; `docs-drift-refresh.yml`. Runs after publish, files an issue/blocks next deploy rather than blocking publish |

### H. Release notes / news

| Feature | Why expected | Complexity | Depends on / notes |
|---------|--------------|------------|--------------------|
| Release body generated by git-cliff on the same commits as the changelog | Already tooling | Low | `cliff.toml`, `release-prepare.yml` |
| `CHANGELOG.md` section plus `docs/news/YYYY-MM-DD-vX.Y.Z-release.md` created in the release PR, published to site and RSS on release | Policy already says notes live there; `feed.xml.ts` exists | Low-Med | Notes file needs Starlight frontmatter (docs governance) so it lands in the sidebar/feed automatically |

### I. Uninstall

| Feature | Why expected | Complexity | Depends on / notes |
|---------|--------------|------------|--------------------|
| `voxup uninstall` (exists, dry-run default off-TTY, never deletes `~/.vox` or `.vox-master-key`) | Table stakes; already strong | Done | Add: live test install -> uninstall -> assert only installer-owned paths and PATH edits are gone |
| Per-channel uninstall instructions (brew, scoop, winget, `cargo uninstall voxup`, docker) and what data is kept | Users arriving via package managers will not run voxup | Low | Docs page, generated from manifest channels |
| Axis desktop uninstall path documented per OS | Desktop archive is placed by voxup (`desktop.rs`, 948 lines) | Low | Existing `uninstall.rs` presumably covers; verify on all 3 OS |

### J. Release pipeline hygiene (cross-cutting, required by "no paper code")

| Feature | Why expected | Complexity | Depends on / notes |
|---------|--------------|------------|--------------------|
| Release tag namespace split: GSD milestones to `milestone-vX.Y`, release trigger `vX.Y.Z[-pre]` | Root cause of zero published releases | Low | `version-tag-guard.yml` special-cases 2-component tags today; invert it |
| Draft -> verify -> publish promotion as a deliberate step | Non-negotiable: publishing is deliberate | Med | Drafts are not visible to unauthenticated clients, so pre-publish verification uses `gh release download` with a token; the real install proof runs AFTER publish against public URLs |
| Post-publish live-install matrix (linux, macos arm64, windows; each channel) running `vox --version == tag`, `vox doctor`, uninstall | The acceptance test for every channel | Med-High | New workflow; reuses `tutorial-verify.vox` pieces |
| Platform matrix decision for macOS Intel | `x86_64-apple-darwin` job hit the 180-min cap and was cancelled; the cap may not be raised | Med | Prefer cross-compiling from an arm64 runner or dropping Intel for 0.6.0 (MEDIUM: hosted Intel runner availability is shrinking; confirm in phase research) |

---

## Differentiators

Valued, not expected. Pick by cost-benefit.

| Feature | Value proposition | Complexity | Depends on / notes | Recommendation |
|---------|-------------------|------------|--------------------|----------------|
| GitHub artifact attestations (`actions/attest-build-provenance`, `actions/attest-sbom`; verify with `gh attestation verify`) | SLSA-style provenance for every binary and the SBOM, two workflow steps, free on public repos, no key custody | Low | Requires `id-token: write`, `attestations: write` in release jobs; `workflow-permissions` guard must allow it | **Include in 0.6.0.** Best security-per-effort item here |
| Signed `release-manifest.json` / `checksums.txt` (ed25519 detached signature, public key pinned in voxup) | Authenticity independent of GitHub account compromise; fits mandatory `vox-crypto` ed25519 policy | Med | Needs a release signing key (user-only secret custody); `vox-crypto` is already in voxup's closure | Defer to 0.6.x unless the user wants it in the first release; attestations cover the headline claim |
| Native attestation verification inside voxup (sigstore bundle check) | Zero-trust install | High | New dependency surface in the 6-crate publish closure | **Defer.** Document `gh attestation verify` instead |
| Project pin file (`vox-toolchain.toml`, honored by `proxy.rs`) | rustup `rust-toolchain.toml` / mise parity; reproducible team installs | Med | `proxy.rs` already multiplexes `vox`; needs a lookup walk-up and an install-on-demand prompt | Defer to 0.7; design the file name now so it is not squatted |
| `voxup install --ml auto` driven by `vox doctor` probe with a human explanation ("found RTX 4090, driver 555, installing CUDA 12 backend") | Ollama/uv-class experience | Med | nvml-probe plugin, hardware tags | Include the explanation in the plan output only |
| Downloaded-size and disk-use preview on the page | Informs GPU choice | Low | Sizes in manifest | Include (free once manifest exists) |
| Version switcher backed by tag-built docs snapshots at `/v0.6/` etc. | Real per-release docs | High | See Anti-Features for the Starlight plugin; each snapshot is a ~930-page static build; Cloudflare Pages static subpath or per-tag deploy | Ship the **mechanism** (snapshot-on-release job, manifest of docs versions) with only `latest` populated at 0.6.0, since no older public version exists. Switcher UI appears when >=2 snapshots exist |
| Per-page `since:` / `until:` frontmatter plus build-time badges ("added in 0.7") | Cheaper than full snapshots, handles gradual drift | Med | `vox-doc-pipeline` lint (frontmatter schema, facet backlog rules: do not backfill in bulk), `docs-freshness.mjs` | Add schema support now; populate going forward, not retroactively |
| Docker image on ghcr.io with the same manifest-verified binaries; tags `0.6.0`, `0.6`, `latest` | Decision 4; CI users | Med | Needs a reproducible `Dockerfile` that installs via voxup (proves the installer) | Include as already decided |
| Homebrew tap / Scoop / winget manifests auto-generated from the manifest and opened as PRs or pushed to the tap | Decision 4; no hand-maintained hashes | Med each | winget needs the signed `.msi` URL (exists in drafts) plus a `WINGET_TOKEN`-style secret (missing); Scoop uses zip; brew formula should install the CLI only and not run voxup | Generate files in the release job; **user-only** token creation isolated |
| News post with "what changed for you" (breaking changes, migration commands) | Trust signal for a pre-1.0 language | Low-Med | cliff `breaking` group, `docs/news/` | Include breaking-change section |
| Install telemetry opt-in beacon | Adoption numbers | Med | telemetry-trust SSOT, ADR-023 | **Skip** (see Anti-Features) |
| Axis in-app updater (Tauri updater plugin) | zed-style experience | High | Requires a separate update-signing keypair and `latest.json` endpoint on top of Apple/Windows signing | **Defer.** Axis updates via `voxup update` |

---

## Anti-Features

| Anti-Feature | Why avoid | What to do instead |
|--------------|-----------|-------------------|
| One archive per tier x ML x OS | Combinatorial explosion (3 tiers x 4 ML x 4 OS) | Ship CLI archives per OS/arch + Axis archive + ML plugin assets; voxup composes tiers. Manifest holds the matrix |
| Independent versioning of first-party plugins in 0.6.0 | ABI is host-locked (`load_code_plugin` refuses mismatch; v11.5 needed an ABI sync) | Plugins share the host version; pin host = pin plugins |
| Download page fetching the GitHub API from the visitor's browser as its primary source | Unauthenticated 60 req/h per IP limit, no draft filtering control, leaks visitor to GitHub, conflicts with telemetry-trust | Build-time render from the manifest; optional small client check for "newer than this page" is allowed but not primary |
| Hardcoded version strings in docs, READMEs, install snippets | Decision 8; this is exactly the drift class | Generate from manifest; add a lint that fails on `v?\d+\.\d+\.\d+` literals inside install fences |
| `starlight-versions` plugin as the versioning mechanism | Copies every doc into per-version content folders; with ~930 pages that multiplies build time and the 30/180-min caps are fixed; plugin is pre-1.0 and last pushed Feb 2025 per search results (MEDIUM; confirm on npm before deciding) | Tag-built snapshots under a version path plus a small switcher component reading the docs-version manifest |
| Full docs snapshot per patch release | Storage and build waste | Snapshot per minor line (`0.6`), patches overwrite |
| Auto-update daemon or silent background self-update | Violates consent norms and telemetry-trust; breaks reproducible CI | Explicit `voxup update`; optional disclosed `vox doctor` check |
| Two update mechanisms for Axis (in-app plus voxup) | Two owners of one binary | Single owner: voxup (and package managers for brew/scoop installs) |
| Our own apt/yum repos, snap, flatpak, AUR, nix packages | Maintenance load unrelated to the first release | Ship `.deb`/`.msi` as plain assets (winget uses the `.msi`); accept community packaging later |
| Verifying SHA-256 only against a file hosted in the same release and calling it "signed" | Integrity, not authenticity | Say so in docs; add attestations; optionally a signed manifest later |
| GPG signatures and per-asset `.sig` sprawl | Tooling friction, key-management burden | Attestations plus platform code signing |
| Making SBOM generation `continue-on-error` on a release | Silent gaps in the artifact set | Fail the release gate if SBOM or checksums are missing; it is the tooling that may flake, not the policy |
| Raising the 30/180-minute caps for macOS Intel or CUDA | Violates non-negotiable | Cross-compile, shard, cache, or drop the target |
| CUDA runtime bundled inside the plugin asset | Licensing and size; users already have a driver | Link dynamically; document driver/toolkit floor; verify on the user's NVIDIA machine (decision 3) |
| Treating a green workflow as proof a channel works | "No paper code" | Every channel has a post-publish live install job |

---

## Feature Dependencies

```
Tag namespace split (milestone-vX.Y vs vX.Y.Z)
  -> RC rehearsal (v0.6.0-rc.N) -> final v0.6.0
Build matrix repaired (macOS Intel cap, CUDA plugin job)
  -> all assets exist -> release-manifest.json (generated + validated by distribution-parity)
Release-manifest.json
  -> voxup install --version / --ml / --plan / list / default
  -> download page (build-time render)
  -> docs install snippets + version badge
  -> Homebrew/Scoop/winget/ghcr generation
  -> release notes verification block
Signing accounts (user-only: Apple, Azure)  -> signed artifacts -> .msi usable by winget
Attestations + SBOM (workflow steps)       -> verification docs
Publish (draft -> verify -> publish) -> post-publish live-install matrix -> docs drift gate against published binary
Docs-version manifest + snapshot job -> version switcher UI (only meaningful with >=2 versions)
installed-by marker -> self-update refusal under package managers
```

## MVP Recommendation (v0.6.0)

Prioritize, in order:

1. Release engineering foundation: tag split, repaired build matrix, RC rehearsal, draft -> publish promotion, `checksums.txt` name fix.
2. `release-manifest.json` as the single contract, validated in `distribution-parity.yml`.
3. voxup gaps: `--version`, `list`/`default`, `--ml <none|cpu|metal|cuda|auto>` with valid-matrix enforcement and `--plan`, installed-by marker, `update --check`.
4. Integrity: checksums, SBOM-required gate, GitHub attestations, platform signing (user-gated, so start accounts immediately).
5. Download page and docs snippets generated from the manifest on `release: published`.
6. Post-publish live-install matrix plus docs drift gate against the published binary (this is the acceptance proof for every channel).
7. Release notes: cliff body, `docs/news` post, RSS.

Defer:
- Native attestation verification in voxup: high complexity, adds dependencies to the publish closure.
- Signed manifest with pinned ed25519 key: needs key custody decision; revisit 0.6.x.
- Project pin file `vox-toolchain.toml`: 0.7, but reserve the name.
- Axis in-app updater: separate signing system, two-owner problem.
- Populated multi-version docs switcher: ship mechanism, populate when a second minor line exists.
- Install telemetry: skip.

## Complexity summary

| Area | Net new work | Reuses |
|------|--------------|--------|
| Manifest | Med | `profiles.v1.yaml`, `catalog.toml`, `distribution-parity.yml` |
| voxup version/ML flags | Med | `install.rs`, `install_plan.rs`, `proxy.rs`, plugin selector tags |
| Signing | High (external accounts) | `release-installers.yml`, `release-gui.yml` |
| Attestations/SBOM | Low | existing anchore step |
| Download page | Med | `docs-astro`, `docs-deploy.yml`, CF secrets |
| Docs versioning | High if snapshots, Low-Med for badges/banners/`since` | `Banner.astro`, `docs-freshness.mjs`, doc-pipeline lint |
| Drift vs released binary | Med | `tutorial-verify.vox`, `vox-drift-check`, `command-sync` |
| Notes automation | Low-Med | `cliff.toml`, `feed.xml.ts` |
| Live-install matrix | Med-High | all of the above |

## Addendum: dev/nightly version scheme, channels, provenance (MILESTONE-CONTEXT items 10-13)

### Reference points (MEDIUM unless noted; from prior knowledge, not re-fetched this session)

| Tool | Channels | Dev identity | Notable |
|------|----------|--------------|---------|
| rustup | `stable` / `beta` / `nightly`, plus dated pins `nightly-YYYY-MM-DD` | `rustc 1.x.y-nightly (hash date)` | Dated nightlies are retained long term; `rust-toolchain.toml` can pin a date; channel names are resolved by a manifest, not a release listing |
| Deno | stable, `--canary` | `x.y.z+<short sha>`; canary pinned by commit hash | `deno upgrade --canary [--version <hash>]`; leaving canary is an explicit act |
| Bun | stable, `--canary` | canary version carries a canary marker plus sha | `bun upgrade --canary` / `--stable` flip both ways |
| uv | stable only (tagged releases) | none | No nightly channel, so no retention policy (LOW on any recent change) |
| Zed | stable / preview / nightly | distinct per-channel version and app identity | Channels install side by side as separate apps |

### Table stakes

| Feature | Why / precedent | Complexity | Depends on / notes |
|---------|-----------------|------------|--------------------|
| SemVer-valid ordering: `0.7.0-dev` (workspace after `v0.6.0`) < `0.7.0-nightly.YYYYMMDD` < `0.7.0-rc.N` < `0.7.0` | Prerelease identifiers compare lexically (`dev` < `nightly` < `rc`), so the proposed names already order correctly with no extra rule. The date is the ordering key; `+build.N` is build metadata and is ignored in precedence | Low | Single source stays `Cargo.toml [workspace.package] version`. Nightly CI rewrites it in the throwaway checkout (one script, then `plugin-surface-sync --write`) instead of committing nightly bumps. `release-build --version nightly-YYYYMMDD` takes a non-semver string today and must emit the semver form |
| Build number computed ONCE per run at full depth and passed as `VOX_BUILD_NUMBER` to every matrix job | `vox-build-meta` already returns `dev` on shallow clones (it does not lie) and honors the env override; but matrix jobs each doing their own checkout would disagree or print `dev` | Low | `compute-ref` job in `nightly-artifacts.yml`; the release-build gate must FAIL if any shipped binary reports `build.dev` |
| `build.N` is informational, never an ordering key | `rev-list --count` is only monotonic on one linear history; it drops after history rewrites (v1.7 already did a history scrub) and differs across branches | Low | Order by the prerelease date; `build.N` is for humans |
| `voxup install --channel stable\|nightly\|<version>`; dated pin `--version 0.7.0-nightly.20261212` | rustup/deno/bun precedent. `stable` = newest non-prerelease, `nightly` = newest published nightly, `<version>` = exact | Med | `channel.rs` lists `per_page=20` and picks the newest non-draft. Once nightlies are published prereleases, 20 consecutive nightlies hide every stable release. Use `/releases/latest` for stable (works once a non-prerelease exists), paginate or filter by tag pattern for nightly, or publish a `channels.json` on the site |
| Channel is sticky: `voxup update` stays on the installed channel; switching is explicit and prints a warning | Deno/Bun make leaving canary explicit | Low | Store the channel beside the `active` toolchain pointer, with the "installed-by" marker |
| Nightly = published **prerelease**, never draft | Drafts are invisible to unauthenticated clients, so voxup cannot install them | Low-Med | Reverses today's `--draft --prerelease` in `nightly-artifacts.yml`. That file's safety header forbids publish/delete, so publish and prune belong in a separate narrow workflow with its own permissions entry |
| Nightly publishes only from a green build plus smoke install; tag stays `nightly-YYYYMMDD` (never `v*`) | Keeps release triggers and GSD `milestone-*` namespaces disjoint | Low | Depends on item 10 (green nightly first); the semver form lives in the manifest |
| Retention: keep the newest N (suggest 14) daily nightlies, delete older. The prune job matches only `^nightly-\d{8}$` AND `prerelease == true`, deletes the tag too, and supports dry-run | Rustup keeps all, but its objects are cheap; our assets include GUI and CUDA payloads, hundreds of MB per night | Low-Med | Hard guard so it can never touch `vX.Y.Z`; log what it deleted. Optionally keep the first nightly of each month for bisecting |
| `--version` shows exact provenance: `vox 0.7.0-nightly.20261212+build.15234 (a1b2c3d4e5f6)` plus channel and target; `--version --verbose` or `vox version --json` adds the 40-char SHA, commit date, dirty flag, channel, target, ML features | Deno/rustc precedent; item 13 | Low | `vox-build-meta` already emits `{ver}+build.{N} ({GITHASH})`; add the dirty marker and channel. No wall-clock build time (keeps builds reproducible); use the commit date. All binaries (`voxup`, `vox-lsp`, `vox-ml-cli`, plugins) report the same string |
| Install a specific dev build by version | Item 13; deno `--canary --version <hash>` precedent | Low | Falls out of `--version <semver>` against retained nightlies. Builds older than the retention window are gone by design; say so |
| Version-requirement checks must not reject prereleases | SemVer `VersionReq` (`>=0.7.0`) does NOT match `0.7.0-nightly.1`. That breaks `min_voxup_version`, plugin `requires`, and docs `since:` on every dev build | Low-Med | Match requirements on the core `major.minor.patch`; keep full precedence only for "is X newer than Y" |
| Dev builds point at the "next" docs with an "unreleased" banner | Item 13 | Low | Reuses the version badge and banner work in section G |

### Plugin version-locking for dev builds

| Build kind | Rule | Reason |
|------------|------|--------|
| Stable / RC | Plugin version == host version, ignoring `+build` metadata | Today's `load_code_plugin` equality check. Rust `semver` equality includes build metadata, so a naive `==` would reject a plugin built a few commits apart |
| Nightly | Equality on the full prerelease identity (`0.7.0-nightly.20261212`); plugins come from the same nightly release | ABI churn is highest on nightlies; mixing nights is how dylib ABI crashes happen. No cross-night plugin reuse |
| Local `-dev` build | Equality on version plus the git hash recorded in the plugin metadata; refuse on mismatch | Contributors rebuild plugins with cargo anyway; no user-facing bypass flag |

### Anti-features

| Anti-Feature | Why avoid | Instead |
|--------------|-----------|---------|
| Publishing nightlies or `-dev` versions to crates.io | Prereleases are permanent (yank only hides), and crates.io ignores build metadata so `build.N` cannot disambiguate | crates.io gets final releases (at most `-rc`); nightlies are GitHub-only |
| MSI/.deb/Axis installers and notarization for nightlies | MSI ProductVersion is numeric only (third field max 65535), so it cannot encode a semver prerelease or `YYYYMMDD`; extra cost and runtime for no user benefit | Nightlies are archives fetched by voxup. Map only stable/RC to MSI versions. macOS arm64 binaries still need the linker's ad-hoc signature (MEDIUM: voxup downloads set no quarantine flag) |
| `rev-list --count` or `GITHUB_RUN_NUMBER` as the ordering key | Not monotonic across rewrites, branches, or workflow renames | Date-based prerelease identifier |
| Committing a version bump per nightly | Churn and Plugin.toml drift-gate noise | Rewrite the version in the ephemeral CI checkout only |
| `update` crossing channels automatically | Silent move from stable to nightly | Explicit `--channel` only |
| Sharing mutable data between channels with no guard | A nightly migrating the shared `~/.vox` DB forward could break rollback to stable (not verified in `vox-db`; MEDIUM risk) | Phase research: schema-version guard or per-channel data dir; at minimum warn on first nightly run |
| Overlapping GSD milestone, nightly and release tag namespaces | Root cause of zero published releases | `milestone-vX.Y`, `nightly-YYYYMMDD`, `vX.Y.Z[-rc.N]` stay disjoint, asserted by `version-tag-guard.yml` |

Overall complexity of this addendum: Med. Mostly CI plumbing (version rewrite, build-number plumbing, prune workflow) plus small voxup changes. The two non-obvious defects to fix are prerelease handling in requirement checks and the `channel.rs` 20-item listing limit.

## Open questions for phase-level research

- CUDA: minimum driver and toolkit version the hosted-runner build produces; whether the plugin dlopens CUDA libs or links at load (affects `--ml auto` messaging). LOW confidence.
- macOS Intel: cross-compile from arm64 vs drop; current hosted Intel runner availability. MEDIUM.
- Whether crates.io Trusted Publishing can replace `CARGO_REGISTRY_TOKEN` (first publish of a new crate name normally needs a token). LOW, not verified here.
- Whether `distribution-parity.yml` can be extended to diff the manifest against built files without exceeding the PR job cap.
- winget: portable zip vs `.msi` installer type, and review latency (external, not controllable).

## Sources

- Repo (HIGH): `crates/voxup/src/{main,install,download,channel,update}.rs`, `crates/voxup/profiles.v1.yaml`, `crates/vox-plugin-catalog/catalog.toml`, `.github/workflows/release-binaries.yml`, `.planning/workstreams/public-release-v116/MILESTONE-CONTEXT.md`
- [Starlight Versions plugin docs](https://starlight-versions.vercel.app/getting-started) and [Starlight versioned-docs discussion #957](https://github.com/withastro/starlight/discussions/957): Starlight has no built-in versioning; plugin is folder-based (MEDIUM)
- [GitHub artifact attestations](https://docs.github.com/en/actions/how-tos/secure-your-work/use-artifact-attestations/use-artifact-attestations): `attest-build-provenance`, `attest-sbom`, `gh attestation verify`; confirm current action major versions before use (MEDIUM)
- [Azure Artifact Signing GitHub Action](https://github.com/Azure/artifact-signing-action) and [GA announcement](https://techcommunity.microsoft.com/blog/microsoft-security-blog/-/4482789): GA Jan 2026, Windows runners only, individuals US/Canada only (MEDIUM)
- [uv installation docs](https://docs.astral.sh/uv/getting-started/installation/index.md): self-update only for standalone-installer installs; versioned installer URLs (MEDIUM)
- [Deno upgrade docs](https://docs.deno.com/runtime/reference/cli/upgrade/): `--version` pin, channels; no dedicated rollback command found (MEDIUM)
- [Ollama Linux docs](https://docs.ollama.com/linux): separate ROCm tarball, script auto-detects GPU (MEDIUM)
- Tauri updater signature requirement, rustup `rust-toolchain.toml`, bun baseline builds, mise lockfile/attestations: prior knowledge, not re-verified this session (LOW-MEDIUM)
