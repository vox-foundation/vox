# Requirements: Vox — v11.6 First Public Release (v0.7.0)

**Defined:** 2026-12-11
**Core Value:** Anyone can install a published, verifiable Vox build (any tier/ML variant, any version) from GitHub, cargo, or voxlang.org — proven by a live install, never by a workflow that merely exists.
**Sources:** MILESTONE-CONTEXT.md (user decisions), research/SUMMARY.md.
**Priority (user, 2026-12-11):** move the release forward unsigned first (GitHub Releases + cargo install); signing accounts are paused and land later.

## v1 Requirements

### Precondition
- [ ] **NIGHTLY-01**: All scheduled nightly workflows (#750 #747 #737 #732 #731 #585 #583) have a green run or a documented owner-only blocker.

### Release safety & tag namespaces
- [ ] **TAG-01**: Release workflows fire only on `vX.Y.Z` / `vX.Y.Z-rc.N` tags; GSD milestone tags (`vX.Y`, `milestone-vX.Y`) and `nightly-*` fire nothing.
- [ ] **TAG-02**: version-tag-guard requires exact Cargo/tag equality and the tagged commit reachable from `origin/main`; the 2-component exemption is gone.
- [ ] **TAG-03**: GSD milestone completion emits `milestone-vX.Y` tags (closing v11.6 cannot trigger a release).
- [ ] **TAG-04**: git-cliff ignores the stale `v0.6.0`/`v0.6.0-rc.4748`/`v0.0.0-test` tags as anchors.

### Version SSOT & build identity
- [ ] **VER-01**: main reads `0.7.0-dev` (workspace, path-dep pins, Plugin.toml, Tauri, clients) via `ssot_probe`.
- [ ] **VER-02**: Every shipped binary reports `X.Y.Z[-pre]+build.N (GITHASH)` with N computed once at full depth; a release gate fails on `build.dev`.
- [ ] **VER-03**: Version ordering `dev < nightly < rc < release` is enforced by one tested comparison; version requirements match prereleases on core `major.minor.patch`.
- [ ] **VER-04**: Plugin host accepts stable/RC plugins whose version equals the host ignoring `+build`, nightly plugins only from the same nightly, and warns (not refuses) for local `-dev`.
- [ ] **VER-05**: MSI uses a documented numeric mapping and ships for stable only; nightlies ship as archives.
- [ ] **VER-06**: After v0.7.0, main bumps to `0.8.0-dev` via `release-prepare` post-release mode.

### Build graph
- [ ] **BUILD-01**: Linux artifacts build in `ubuntu:22.04` (glibc ≤ 2.35), enforced by a GLIBC symbol gate.
- [ ] **BUILD-02**: Each (target, package) builds once; installers, bundles, GUI sidecars consume artifacts; every job stays under the 180-min cap.
- [ ] **BUILD-03**: CUDA plugin builds in an `nvidia/cuda` devel container; `ldd` shows only `libcuda.so.1` as a non-system dep.
- [ ] **BUILD-04**: macOS x86_64 either builds under the cap or is dropped for 0.7.0 with a visible note.
- [ ] **BUILD-05**: A release cannot publish with a missing required asset, SBOM, or checksum (manifest gate replaces `continue-on-error`).

### Manifest & installer
- [ ] **INST-01**: Each release carries `release-manifest.json` (assets per OS×arch, sha256, size, tier membership, valid ML backends, min voxup) and one `checksums.txt` derived from it.
- [ ] **INST-02**: `voxup install --tier minimal|default|full --ml none|cpu|metal|cuda|auto` installs every tier on Linux/macOS/Windows from a published release.
- [ ] **INST-03**: `voxup install --version <semver>` / `--channel stable|nightly` resolve correctly; stable never resolves to a prerelease.
- [ ] **INST-04**: `voxup list`, `default`, `update --check`, `uninstall` work; voxup refuses self-update of package-manager installs.
- [ ] **INST-05**: `install.sh` / `install.ps1` are thin wrappers over voxup and work from a clean machine.

### cargo
- [ ] **CARGO-01**: `cargo install --git https://github.com/vox-foundation/vox --tag vX.Y.Z vox-cli` and `… voxup` build and run on a clean runner (no crates.io needed).
- [ ] **CARGO-02**: `cargo binstall` resolves prebuilt voxup/vox binaries from the GitHub release.
- [ ] **CARGO-03**: The 9-crate voxup + plugin-SDK closure is published to crates.io and `cargo install voxup --locked` works in an empty CARGO_HOME (needs user token).

### Pipeline & proof
- [ ] **PIPE-01**: One `release.yml` orchestrates build → manifest → attest → draft → smoke-draft → human Publish → smoke-public.
- [ ] **PIPE-02**: `v0.7.0-rc.1` is published (unsigned) and a clean-runner matrix (3 tiers × 3 OS, deb on 22.04/24.04, anonymous downloads, fresh HOME) passes against it.
- [ ] **PIPE-03**: GitHub build-provenance and SBOM attestations verify with `gh attestation verify`.
- [ ] **PIPE-04**: `v0.7.0` final is published and the same matrix passes against it.

### Channels
- [ ] **CHAN-01**: Homebrew tap formula installs `vox` (cask only after notarization).
- [ ] **CHAN-02**: Scoop bucket installs `vox` on Windows.
- [ ] **CHAN-03**: winget `VoxFoundation.Vox` submission PR is green.
- [ ] **CHAN-04**: `ghcr.io/vox-foundation/vox:<version>` runs `vox --version` publicly.

### Site & docs
- [ ] **SITE-01**: Publishing a release redeploys voxlang.org with no manual step.
- [ ] **SITE-02**: voxlang.org/download renders OS × tier × ML × version from the manifest at build time, plus `/install.sh` and `/install.ps1`.
- [ ] **SITE-03**: Docs carry a version badge, latest-vs-older banner, `since:`/`until:` frontmatter; install snippets are generated, and a lint fails on hardcoded version literals.
- [ ] **SITE-04**: A drift gate installs the published binary and fails on docs referencing commands/flags it lacks (honoring `since:`).

### Nightly channel
- [ ] **NIGHT-01**: Nightlies publish as non-draft prereleases `0.X.0-nightly.YYYYMMDD` (tag `nightly-YYYYMMDD`) from the same reusable build.
- [ ] **NIGHT-02**: A guarded prune keeps the newest 14 nightlies + first of each of the last 3 months and never touches `vX.Y.Z`.
- [ ] **NIGHT-03**: `voxup --channel nightly` installs the newest nightly; stable users never receive one.

### Signing (paused by user 2026-12-11; resumes when accounts are ready)
- [ ] **SIGN-01**: macOS CLIs, plugin dylibs, and the Axis app/dmg are Developer ID signed and notarized; `codesign --verify --strict` passes and a signed `vox` loads a signed plugin.
- [ ] **SIGN-02**: Windows exes/dlls/installers are signed via Azure Artifact Signing with timestamps; `signtool verify /pa` passes.
- [ ] **SIGN-03**: Stable tags hard-fail when signing secrets are missing; RC/nightly may be unsigned.

### GPU
- [ ] **GPU-01**: `gpu-smoke.vox` passes on a user NVIDIA machine against the RC CUDA plugin; evidence JSON committed and referenced from the manifest.

## Future Requirements
- Versioned docs snapshots (starlight-versions or per-version Pages) — when a second minor line exists.
- Native attestation verification in voxup; ed25519-signed manifest.
- Axis in-app updater; full-graph `vox-cli` crates.io publish; independent plugin versioning.
- Signing identity moves from individual to Vox Foundation once incorporated.

## Out of Scope
| Feature | Reason |
|---|---|
| `cargo install vox` | Name owned by another project |
| Nightlies on crates.io / winget / Scoop / Homebrew | Prereleases are irreversible there; nightly is a voxup channel |
| Raising the 30/180-min job caps | Repo policy; shard or drop instead |
| Deleting/re-pointing old `v0.6.0` tags | User decision: leave history untouched |
| Install telemetry | Telemetry-trust policy |

## Traceability

| Requirement | Phase | Status |
|-------------|-------|--------|
| NIGHTLY-01 | Phase 650 | Pending |
| TAG-01 | Phase 651 | Pending |
| TAG-02 | Phase 651 | Pending |
| TAG-03 | Phase 651 | Pending |
| TAG-04 | Phase 651 | Pending |
| VER-01 | Phase 652 | Pending |
| VER-02 | Phase 652 | Pending |
| VER-03 | Phase 652 | Pending |
| VER-04 | Phase 652 | Pending |
| VER-05 | Phase 652 | Pending |
| BUILD-01 | Phase 653 | Pending |
| BUILD-02 | Phase 653 | Pending |
| BUILD-03 | Phase 653 | Pending |
| BUILD-04 | Phase 653 | Pending |
| INST-01 | Phase 654 | Pending |
| INST-02 | Phase 654 | Pending |
| INST-03 | Phase 654 | Pending |
| INST-04 | Phase 654 | Pending |
| INST-05 | Phase 654 | Pending |
| CARGO-01 | Phase 654 | Pending |
| PIPE-01 | Phase 655 | Pending |
| PIPE-02 | Phase 655 | Pending |
| PIPE-03 | Phase 655 | Pending |
| BUILD-05 | Phase 655 | Pending |
| CARGO-02 | Phase 655 | Pending |
| CHAN-01 | Phase 656 | Pending |
| CHAN-02 | Phase 656 | Pending |
| CHAN-04 | Phase 656 | Pending |
| SITE-01 | Phase 657 | Pending |
| SITE-02 | Phase 657 | Pending |
| SITE-03 | Phase 657 | Pending |
| SITE-04 | Phase 657 | Pending |
| NIGHT-01 | Phase 658 | Pending |
| NIGHT-02 | Phase 658 | Pending |
| NIGHT-03 | Phase 658 | Pending |
| SIGN-01 | Phase 659 | Pending |
| SIGN-02 | Phase 659 | Pending |
| SIGN-03 | Phase 659 | Pending |
| GPU-01 | Phase 660 | Pending |
| PIPE-04 | Phase 661 | Pending |
| CARGO-03 | Phase 661 | Pending |
| CHAN-03 | Phase 661 | Pending |
| VER-06 | Phase 661 | Pending |

**Coverage:** 43/43 v1 requirements mapped to exactly one phase (650-661); 0 orphans, 0 duplicates.

Notes:
- INST-02 and INST-05 are implemented and proven on a staged release directory of real CI-built artifacts in Phase 654, then re-proven against the published release by the PIPE-02 matrix in Phase 655.
- CARGO-01 is proven at a pinned git rev in Phase 654 and re-run with `--tag v0.7.0-rc.1` in Phase 655; CARGO-02 needs a published release and closes in Phase 655.
- CARGO-03, CHAN-03, PIPE-04, and VER-06 require the stable `v0.7.0` tag and close in Phase 661; crates.io and winget are rehearsed on rc.1 in Phase 656.

---
*Requirements defined: 2026-12-11*
*Traceability filled by roadmap: 2026-12-11*
