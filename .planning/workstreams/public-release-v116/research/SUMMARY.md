# Project Research Summary

**Project:** Vox (vox-foundation/vox) — milestone v11.6 First Public Release
**Domain:** Release engineering + multi-channel distribution of a Rust + Tauri 2 toolchain with dylib plugins
**Researched:** 2026-12-11
**Confidence:** MEDIUM-HIGH

Detail lives in STACK.md, FEATURES.md, ARCHITECTURE.md, PITFALLS.md. MILESTONE-CONTEXT.md is authoritative on user decisions; its last section (first public version **v0.7.0**) supersedes every "v0.6.0" in the four research files.

## Version vocabulary (use everywhere)

| Kind | Workspace / CARGO_PKG_VERSION | Git tag | Notes |
|---|---|---|---|
| Old tags | — | `v0.6.0`, `v0.6.0-rc.4748`, `v0.0.0-test` | Untouched on origin, never re-pushed; nothing published from them |
| Dev (main, early milestone → release) | `0.7.0-dev` | none | main moves 0.6.0 → 0.7.0-dev |
| Nightly pre-release | `0.7.0-nightly.YYYYMMDD` (CI-rewritten, never committed) | `nightly-YYYYMMDD` | GitHub prerelease, not draft |
| Release candidate | `0.7.0-rc.N` | `v0.7.0-rc.N` | Prerelease, never `latest`; rehearses full pipeline |
| First public release | `0.7.0` | `v0.7.0` | Only version published to crates.io |
| Dev post-release | `0.8.0-dev` | none | Post-release bump PR right after v0.7.0 |
| Nightly post-release | `0.8.0-nightly.YYYYMMDD+build.N` | `nightly-YYYYMMDD` | `+build.N` informational only |
| GSD milestone | — | `milestone-vX.Y` | New namespace, triggers nothing |

Ordering: `0.7.0-dev < 0.7.0-nightly.* < 0.7.0-rc.N < 0.7.0 < 0.8.0-dev`. Display string: `0.7.0-rc.1+build.N (GITHASH)`.

## Executive Summary

No release has ever been published, for structural reasons. GSD milestone tags (v7.5, v9.8 — and v11.6 when this milestone closes) match the `v*` release trigger. Six workflows each rebuild fat-LTO vox-cli, so macOS legs sit at the 180-min cap (arm64 2h55m, Intel cancelled). Consumers can't install what producers emit: per-binary archives vs tier installs, `checksum.txt` vs `checksums.txt`, and voxup `fetch_latest` picking the newest published release, prereleases included.

Recommended approach: keep the existing workflows and git-cliff, convert them into reusables under one `release.yml` orchestrator that builds each (target, package) once, and make a single `release-manifest.json` the contract read by voxup, install scripts, the /download page, package-manager generators, and the docs drift gate.

Top risks in order:
1. Closing v11.6 pushes tag `v11.6` and fires the release fan-out.
2. `ubuntu-latest` = 26.04 (glibc 2.43); the CUDA failure was an NVIDIA apt-repo gap on that image, not a compile error.
3. Long-lead user-only enrollments: Apple, Azure Artifact Signing, crates.io token, tap/winget.
4. Irreversible steps (crates.io versions, winget identifier) need a public `v0.7.0-rc.N` rehearsal first.
5. "Paper code" — mitigated by proving every channel with a clean-runner install from the published artifact.

Nightlies green (Phase 650) is the precondition for release phases; only the small namespace/trigger safety PR may precede it.

## Reconciled conflicts

| # | Conflict | Decision | Rationale |
|---|---|---|---|
| 1 | Version numbering | First public = v0.7.0 (table above); old v0.6.0 tags stay as history | User final decision. Set git-cliff `tag_pattern` so the stale May `v0.6.0` tag isn't the changelog/bump anchor; hand-write first release notes. version-tag-guard requires exact Cargo/tag equality and the tagged commit reachable from `origin/main`. |
| 2 | starlight-versions | Maintained (0.10.2, 2026-10-30); FEATURES' "stale" claim corrected. Ship since/until frontmatter, `<VersionBadge>`, latest-vs-older banner (Banner.astro exists) now; defer snapshots until a second minor line exists (0.8.0). | Both agree on near-term scope; the cost objection (~933 pages folder-copied × N versions) stands. Revisit with real build-time data: starlight-versions vs per-version Cloudflare Pages deployments. |
| 3 | Nightly stamps CARGO_PKG_VERSION? | **Yes.** Nightly runs existing `ssot_probe --write` in its throwaway checkout (workspace, path-dep pins, every Plugin.toml, tauri version, clients/*) → `0.7.0-nightly.YYYYMMDD` (later `0.8.0-nightly.*`); nothing committed. Plugin check becomes semver-aware: stable/RC = equality of core+prerelease ignoring `+build`; nightly = full prerelease identity (same-night plugins only); local `-dev` = warn-only. | ARCHITECTURE's objection (plugins would need rewriting) is solved because `ssot_probe` rewrites Plugin.toml in the same pass. Not stamping leaves nightly and stable with identical semver, so voxup update, docs `since:`, and bug reports can't order or distinguish them. |
| 4 | glibc ceiling | **Build all Linux artifacts in `container: ubuntu:22.04`** on ubuntu-latest (glibc 2.35); CUDA plugin in `nvidia/cuda:12.6.3-devel-ubuntu22.04`. CI gate: max `GLIBC_` symbol in CLI/plugin .so/GUI ≤ 2.35. Public smoke also in ubuntu:22.04. | Container is independent of runner-image rotation (a pinned `ubuntu-22.04` label will itself retire) and also fixes the CUDA apt failure. Bootstrap git/toolchain in-container before checkout. |
| 5 | Publish path | **Human clicks Publish on the CI-assembled draft.** Tag push builds → signs → hashes → attests → stages draft; `smoke-draft` verifies via authenticated download and `voxup --release-dir`; the click fires `release: released` (or `published` for RC, filtered on `!prerelease` for stable fan-out) → fan-out + docs deploy + public smoke. Fan-out workflows also accept `workflow_dispatch(tag)` for reruns. Environments with required reviewers guard only irreversible channels (crates-io, winget). | A hidden publish by GITHUB_TOKEN fires no downstream events (only workflow_dispatch/repository_dispatch exempt); making it work needs a PAT/App token or in-run needs-chaining. The human click is deliberate and reliably fires events. Hidden-publish protection comes from rehearsing each release as a public `v0.7.0-rc.N` with the full anonymous live-install matrix. |

Smaller calls: winget via Komac; Scoop via the bucket's own Excavator autoupdate; Homebrew formula template-rendered from the manifest; ghcr amd64-only unless an aarch64-linux leg lands cheaply (then multi-arch via native `ubuntu-24.04-arm`, COPY of release binaries, no QEMU/rebuild); crates.io one-time token for first publish of each of 9 crates, then per-crate trusted publishing; no shared manifest-types crate (would need a USER-AUTHORIZED crate-edge) — schema in `contracts/distribution/` + two golden-tested serde structs.

## Key Findings

### Stack
Keep release-prepare + git-cliff + ssot_probe; do not adopt cargo-dist, release-plz, cargo-release (lockstep 144-crate workspace, 9 publishable). Containers ubuntu:22.04 / nvidia/cuda replace `Jimver/cuda-toolkit`. New `vox ci release-manifest` generates `release-manifest.json`. crates.io: `rust-lang/crates-io-auth-action` v1.0.6 + `cargo publish -p …` after bootstrap token. `[package.metadata.binstall]` on voxup and vox-cli. Windows: `Azure/artifact-signing-action@v2` + `azure/login@v3` OIDC + `artifact-signing-cli` as Tauri signCommand. macOS: native codesign/notarytool, API-key notarization, `apple-actions/import-codesign-certs@v7.2.0`. Komac v2.17.2; Homebrew tap; Scoop bucket; docker/* actions; optional `actions/attest` v4. `macos-15-intel` is a secondary lever for x86_64 macOS (last Intel image, sunsets ~2027). `profiles.v1.yaml` `publish.crates` lacks 4 of 9 closure crates (vox-bounded-fs, vox-mesh-types, vox-scaling-policy, vox-secrets). All 9 names free (checked 2026-12-11). Trusted publishing is blocked from `workflow_run`/`pull_request_target`.

### Features
**Must have:** manifest + valid tier×ML×OS matrix; one merged `checksums.txt`; voxup `--version`, `--channel stable|nightly|<ver>`, `--ml none|cpu|metal|cuda|auto` (default none; auto only for full), `--plan`, `list`, `default`, `update --check`, installed-by marker; RC rehearsal + draft→verify→publish; post-publish live-install matrix; required SBOM; attestations; platform signing; build-time /download page; generated docs snippets + version badge + banner; drift gate against the published binary; build number computed once and passed as `VOX_BUILD_NUMBER`/`VOX_GIT_HASH` with a gate failing any `build.dev`; prerelease-aware version-requirement matching; voxup `fetch_latest` = highest stable semver with `prerelease == false` before any nightly is published.
**Should have:** attestations, since/until, `vox version --json`, news breaking-changes section, sizes on /download.
**Defer:** native sigstore verify, ed25519-signed manifest, `vox-toolchain.toml` (reserve name), Axis in-app updater, populated multi-version switcher, install telemetry (skip), independent plugin versioning.

### Architecture
`release.yml` orchestrating reusables: plan → build (target×package) → sign → manifest/checksums → attest → stage draft → smoke-draft → human publish → smoke-public → drift-released → fan-out (crates.io, brew, scoop, winget, ghcr, docs-deploy, news) → smoke-channels. Nothing rebuilds vox-cli. Three disjoint tag namespaces with a strict-regex first-job gate. The site consumes the manifest and is never the installer's source of truth.

### Critical pitfalls
1. Milestone closure fires `v*` triggers → narrow globs, regex gate, drop the 2-component exemption, GSD tags to `milestone-vX.Y`.
2. glibc 2.43 + CUDA apt failure → containers, ELF GLIBC gate, `ldd` gate on the CUDA .so (only libcuda.so.1 as non-system dep), documented arch list.
3. macOS at the cap + duplicated fat-LTO builds → build once, shard, de-dupe, consider thin LTO, warm dist deps cache from main (measure against the 10 GB budget); if an Intel shard still exceeds ~150 min, drop `x86_64-apple-darwin` for 0.7.0 with a visible note. Never raise the cap.
4. Producer/consumer asset drift (checksum names, per-binary vs tier archives, `fetch_latest`).
5. Silent partial releases from `continue-on-error` + optional SBOM → manifest gate; any allowed-gap ledger is USER-AUTHORIZED.
6. Signing: hash only after signing; macOS library validation rejects ad-hoc/other-team plugin dylibs → sign all dylibs + ADR on disable-library-validation; bare CLIs can't be stapled and `spctl` misreports them → codesign + `notarytool log` for CLIs, spctl/stapler only on dmg/app; Azure certs ~3-day life → timestamp mandatory; Azure org validation may fail for a Foundation formed 2026-09; Apple enrollment type fixes Team ID and Keychain identity.
7. crates.io/winget irreversibility; first publish needs a token; publish from a clean tag checkout; prove with `cargo install voxup --locked` in an empty CARGO_HOME.
8. Plugin exact-version coupling → every patch release rebuilds every plugin; default lockstep with a cheap rebuild-all path + an N-1 plugin load test.

## Implications for Roadmap

Suggested phases (numbers after 650 are proposals):

- **650 Nightlies green** — precondition, parallel session (#750 #747 #737 #732 #731 #585 #583). No research.
- **651 Namespace & trigger safety** — must precede ANY milestone completion, including closing v11.6. Narrow globs in release-binaries/installers/gui and version-tag-guard (verify glob `+` semantics with a throwaway tag); strict-regex first job; exact Cargo/tag equality + main-reachability; delete 2-component exemption; GSD tooling prefix `milestone-vX.Y` (config outside repo); cliff `tag_pattern`; keep `draft: true` for now. One small PR; may land while 650 is in progress. Old tags left alone. Do not run complete-milestone for v11.6 until merged.
- **652 Version SSOT & build identity** — main 0.6.0 → 0.7.0-dev via ssot_probe (34 path-dep pins, Plugin.toml set, clients, tauri literal); `vox ci release-plan`; `VOX_GIT_HASH` override + channel emit in vox-build-meta; `build.dev` gate; build number computed once; semver-aware plugin check; MSI mapping (MSI stable-only, nightlies NSIS/portable); deb `~` prerelease; ordering unit test; `release-prepare` modes release|rc|post-release with an App token. No research (in-repo).
- **653 Build graph repair** — ubuntu:22.04 + nvidia/cuda containers; (target, package) sharding incl. `--package voxup`; MSI/DEB/brew/bundles/GUI sidecars consume artifacts; dist cache seed; GLIBC/ldd gates; Intel macOS decision; optional aarch64-linux; Windows CUDA built or removed from Plugin.toml; contract tests rewritten, not deleted. **Research: YES** (CUDA arch/driver floor, Intel timing, Metal on hosted VMs, cache budget).
- **654 Release manifest & voxup** — schema + fixture + generator; reconcile publish list with `_public.toml` (+4 crates, both profiles copies identical); voxup flags, per-binary asset fetch, stable-resolution fix with pagination, installed-by marker; thin install scripts; one `checksums.txt`; binstall metadata. Can start on a fixture during 653. Research: moderate (`vox plugin install` non-interactive with plugin-dir override?).
- **655 Orchestrated pipeline + unsigned RC rehearsal** — `release.yml`, `release-smoke.yml`, required SBOM, attestations, `v0.7.0-rc.1` published by human click, clean-runner matrix (3 tiers × 3 OS, deb on 22.04/24.04, msi silent install/uninstall, anonymous downloads, fresh HOME). Unsigned only for RC/nightly. Check immutable-releases setting first; enable it only after promote has run once.
- **656 Signing** — start day one in parallel with user enrollments; land when accounts exist. macOS sign + notarize (CLIs, all dylibs, Tauri app/dmg), Windows Artifact Signing via OIDC with mandatory timestamp, hard-fail on stable without secrets, evidence checks. **Research: YES** (Azure eligibility, entitlements/JIT for wasm runtime, library-validation ADR).
- **657 crates.io** — 9-crate set, per-crate metadata/include, `publish=false` default + metadata gate, packaging check on PRs, bootstrap-token publish → trusted publishing + enforce mode, owner team, clean-env proof. Standard.
- **658 Channels** — Homebrew tap (cask only after notarization), Scoop, winget via Komac (first version manual), ghcr; each with a live-install proof. winget = proven when its PR is green, with a scheduled follow-up check. Light research.
- **659 voxlang.org auto-deploy, docs versioning, drift gate** — docs-deploy on `release` + `workflow_dispatch(release_tag)`; build-time /download; `<InstallCommand/>`; /install.sh, /install.ps1; news; since/until; badge + banner; install-literal lint; `vox ci cli-surface --json`; drift-released on the RC; scheduled drift job; single deploy path from this repo. Light research (sibling-repo sync).
- **660 Nightly channel** — nightly calls the same reusables, published non-draft prerelease, guarded prune (`^nightly-[0-9]{8}$`, prerelease-only, newest 14 + first of each of last 3 months, dry-run), `voxup --channel nightly`. Do not enable publishing until the 654 `fetch_latest` fix is live.
- **661 GPU smoke on the user's NVIDIA machine** — evidence JSON committed.
- **662 Cut v0.7.0 + post-release** — release PR, tag, human Publish, proofs, bump to `0.8.0-dev`, nightlies → `0.8.0-nightly.*`.

Ordering rationale: 650 gates release work (651 is the sole exception); 652 before 653 because builds consume plan outputs; 654 overlaps 653 on a fixture; 656 and enrollments start day one but land late; 657–659 only after a proven RC; 660 may follow v0.7.0 if time-boxed.

Skip research: 651, 652, 657, 660, 662. Needs research: 653, 656, 654 (plugin install), 659 (sibling repo).

## User-only actions

| Action | Needed for | Lead time / notes | Fallback |
|---|---|---|---|
| Apple Developer enrollment (decided: Individual now, Foundation org later; a later move = new Team ID); Developer ID Application cert (.p12); App Store Connect API key; `APPLE_*` secrets in env `release-signing` | macOS signing, notarization, Homebrew cask | days–weeks | RC/nightly unsigned; cask withheld |
| Azure paid subscription, Microsoft.CodeSigning provider, Artifact Signing account, identity validation (portal-only), certificate profile, OIDC app registration + federated credential | Windows signing, winget trust | days–weeks; individual validation US/Canada only | SignPath Foundation, OV cert on HSM |
| crates.io owner account/team + scoped `CARGO_REGISTRY_TOKEN` (publish-new, publish-update); then trusted-publisher setup ×9 (UI only), enforce mode, delete token | crates.io | hours | `cargo install --git` only |
| Create `vox-foundation/homebrew-vox` + `vox-foundation/scoop-vox`; `HOMEBREW_TAP_TOKEN` (tap-only fine-grained PAT or App) | Homebrew, Scoop | minutes | channel skipped |
| winget: fork winget-pkgs, classic PAT `public_repo` as `WINGET_TOKEN`, first `komac new` for `VoxFoundation.Vox` | winget | moderator review days–weeks | non-blocking for v0.7.0 |
| ghcr package visibility → public after first push | container proof | one click | proof fails |
| GitHub Environments with required reviewers: `release-signing` (tags only), `crates-io`, winget | signing, irreversible channels | minutes (admin) | — |
| GitHub App or PAT for `release-prepare` PRs; cross-repo dispatch token only if `../voxlang.org` stays a separate deploy target | release-prepare, site | minutes | single deploy path avoids it |
| Tag-protection ruleset for `v*`; immutable-releases decision | tag safety | minutes | — |
| Configure GSD tooling to emit `milestone-vX.Y` | Phase 651, before closing v11.6 | outside repo | — |
| NVIDIA machine runs `gpu-smoke.vox`, attaches evidence JSON | CUDA claim | after RC with CUDA plugin | docs say "built, not hardware-verified" |
| Delete old drafts (v9.8, v9.0, v7.6, v7.5, nightly-20261126) | clean slate | minutes | optional |
| Decisions: plugin-compat policy, Intel macOS scope, brew formula name | pipeline shape | before 653/656 | — |

## Confidence

| Area | Level | Notes |
|---|---|---|
| Stack | MEDIUM-HIGH | Versions verified via GitHub/npm 2026-12-11; Azure org eligibility and Tauri/MSI prerelease rule LOW-MEDIUM |
| Features | MEDIUM-HIGH | Repo behavior read directly; ecosystem comparisons partly prior knowledge; one claim corrected |
| Architecture | MEDIUM-HIGH | Code/workflow defects verified; GitHub platform behaviors (event suppression, tag cache, immutable releases) MEDIUM |
| Pitfalls | MEDIUM-HIGH | Run 47246199184 and tag facts verified; Apple/winget/Homebrew policy from memory |

**Overall:** MEDIUM-HIGH

### Gaps to address
- Signer region (Azure individual = US/Canada only) — confirm before 656.
- Plugin compatibility policy (default lockstep, warn-only dev; or ABI range) — N-1 load test either way.
- Intel macOS: `macos-15-intel` or drop for 0.7.0 — measure in 653.
- CUDA arch list, driver floor, runtime-lib linkage; Windows CUDA job feasibility.
- Metal on hosted macOS VMs (likely install-only in CI).
- Homebrew formula name (`vox` vs `voxlang`; installation.md notes a collision) and tap name.
- `../voxlang.org` sync mechanism not found in this repo.
- Tauri/WiX prerelease and fourth-field rules — throwaway bundle in 652.
- Nightly vs stable sharing `~/.vox` data — per-channel guard or warning.
- Immutable-releases setting on the repo.
- Tag-glob `+` semantics — verify in 651.
- `publish.enabled` flip belongs in the release PR only.

## Sources
- **Primary (HIGH):** repo workflows, voxup, vox-build-meta, ci subcommands, catalog; run 47246199184 logs; `git ls-remote --tags`; Rust blog crates.io updates (2025-07, 2026-01) + Cargo publishing reference; GitHub runner docs; Tauri config reference; binstall docs; Komac README; npm registry.
- **Secondary (MEDIUM):** Azure Artifact Signing quickstart/FAQ; Tauri Windows signing guide; winget repository docs; Homebrew release notes; GitHub changelog.
- **Tertiary (LOW):** Azure org validation rules; ghcr default-private; Apple/Homebrew policy details; crates.io new-crate rate limits; CUDA PTX/driver compat; SignPath terms.

---
*Research completed: 2026-12-11*
*Ready for roadmap: yes*
