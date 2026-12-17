# Roadmap: Vox

## Overview

Vox has never published a release. GSD milestone tags (`v7.5`, `v9.8`, and `v11.6` when this milestone closes) match the `v*` release trigger, the macOS legs sit at the 180-minute cap because six workflows each rebuild fat-LTO `vox-cli`, and producers emit assets that consumers cannot install. Milestone v11.6 fixes that in the order the user set on 2026-12-11: get nightlies green, make tags safe, fix version identity, repair the build graph, define one release manifest and a voxup that reads it, then orchestrate and publish an **unsigned `v0.7.0-rc.1`** on GitHub (installable with voxup, `cargo install --git`, and `cargo binstall`) and prove it with a live clean-runner install matrix. Channels (Homebrew, Scoop, ghcr), voxlang.org auto-deploy with versioned docs, and the nightly channel follow the proven RC. Signing (paused until the user's Apple and Azure accounts exist) and the NVIDIA GPU smoke test land late and never block the RC. The stable `v0.7.0` cut, its stable-only irreversible publishes (crates.io, winget), and the bump of `main` to `0.8.0-dev` come last.

Non-negotiables carried into every phase: no paper code (every channel is proven by a live install from the published artifact), release objects are published only deliberately by a human, the 30/180-minute job caps are never raised, and user-only actions are isolated so unblocked work proceeds first.

## Milestones

- 🚧 **v11.6 First Public Release — Vox v0.7.0 Distribution** - Phases 650-661 (in progress)

## Phases

**Phase Numbering:**
- Integer phases (650, 651, ...): Planned milestone work, continuing from the last used phase (649)
- Decimal phases (650.1, ...): Urgent insertions (marked with INSERTED)

Decimal phases appear between their surrounding integers in numeric order.

- [ ] **Phase 650: Nightlies Green** - Verify all seven failing scheduled workflows are green (or owner-blocked) and close their issues; precondition for release work
- [x] **Phase 651: Tag Namespace & Release-Trigger Safety** - Only a deliberate `vX.Y.Z[-rc.N]` tag on `main` can start a release; GSD milestone tags move to `milestone-vX.Y` (`version-tag-guard.yml`, #789)
- [x] **Phase 652: Version SSOT & Build Identity** - `Cargo.toml` at `0.7.0`; `release-prepare.yml` implemented (#789)
- [x] **Phase 653: Build Graph Repair** - Build each (target, package) once (`release-binaries.yml`, `release-gui.yml`, thin LTO #813, prebuilt macOS sidecars #808, Linux ML plugin #800)
- [x] **Phase 654: Release Manifest, voxup Installer & cargo Install Paths** - `crates/voxup` and `release-installers.yml` implemented (#789)
- [x] **Phase 655: Orchestrated Pipeline & Unsigned v0.7.0-rc.1** - `v0.7.0-rc.1`..`v0.7.0-rc.4` tagged; tagless release rehearsal added (#815)
- [x] **Phase 656: Distribution Channels Rehearsed on rc.1** - `release-homebrew.yml` (#805), `release-scoop.yml` (#806), `release-winget.yml` (#807), `release-crates.yml` (#804) landed
- [ ] **Phase 657: voxlang.org Auto-Deploy, Versioned Docs & Drift Gate** - `docs-deploy.yml` present; release-trigger & versioned download/drift verification pending
- [ ] **Phase 658: Nightly Channel** - `nightly.yml` / `nightly-artifacts.yml` / `nightly-report.yml` present; live channel verification pending
- [ ] **Phase 659: Signing (accounts-gated)** - macOS Developer ID + notarization and Windows Artifact Signing on real artifacts; stable hard-fails without secrets
- [ ] **Phase 660: GPU Smoke on NVIDIA Hardware** - The shipped CUDA plugin passes `gpu-smoke.vox` on the user's NVIDIA machine; evidence committed
- [ ] **Phase 661: Cut v0.7.0, Stable-Only Publishes & Post-Release Bump** - Publish v0.7.0, crates.io, winget; prove with the live matrix; move `main` to `0.8.0-dev`

## Phase Details

### Phase 650: Nightlies Green
**Goal**: Every scheduled nightly workflow runs green on `main` (or has a documented owner-only blocker), so release work starts from a trustworthy CI baseline.
**Depends on**: Nothing (first phase; fixes are made in a parallel session, this phase verifies and closes out)
**Requirements**: NIGHTLY-01
**Success Criteria** (what must be TRUE):
  1. `gh run list` shows the latest run on current `main` of each of the seven failing scheduled workflows (Nightly #583, Mutation vox-compiler #585, GUI Cross-Platform Build #731, Differential gate #732, Harness Eval Nightly Live #737, Docs Drift Refresh #747, Nightly Artifacts #750) concluded `success`, or the workflow is listed in a written blocker table with an owner-only reason.
  2. Issues #583, #585, #731, #732, #737, #747, #750 are closed with a link to the green run (or carry an owner-only blocker comment), and `gh issue list --label nightly-failure --state open` shows nothing beyond those documented blockers.
  3. `vox ci status` prints no failed or timed-out scheduled jobs for `main` other than the documented blockers.
**Plans**: TBD
**Research**: None.
**User-only**: Resolving any blocker that needs an owner credential or repo setting.

### Phase 651: Tag Namespace & Release-Trigger Safety
**Goal**: Nothing except a deliberate `vX.Y.Z` or `vX.Y.Z-rc.N` tag on `main` can start a release, and GSD milestone closure can never fire release workflows.
**Depends on**: Nothing hard (one small PR; may land while Phase 650 is in progress). Must merge before ANY milestone completion, including closing v11.6.
**Requirements**: TAG-01, TAG-02, TAG-03, TAG-04
**Success Criteria** (what must be TRUE):
  1. Pushing three throwaway tags (`v99.9`, `milestone-v99.9`, `nightly-20990101`) produces zero release-workflow runs (`gh run list --event push` filtered to the release workflows is empty after the push); the tags are deleted afterward.
  2. A throwaway `v0.0.1-rc.1` tag placed on a commit that is not on `origin/main` (and, separately, one whose Cargo.toml version differs from the tag) starts the workflow but fails red at the first-job regex/equality/main-reachability gate, with zero build jobs started; the 2-component exemption no longer exists in `version-tag-guard.yml`.
  3. Running the GSD milestone-completion tag step against a scratch clone creates `milestone-vX.Y` and not `vX.Y`, so closing v11.6 cannot trigger a release.
  4. `git cliff` (changelog and bump-version dry run) treats `v0.6.0`, `v0.6.0-rc.4748`, and `v0.0.0-test` as non-anchors: no `0.6.0` section appears and the unreleased range starts from the correct base.
**Plans**: TBD
**Research**: None (verify GitHub tag-glob `+` and pattern semantics with the throwaway tags in criterion 1).
**User-only**: Configure the GSD tooling (outside this repo) to emit `milestone-vX.Y`; create the `v*` tag-protection ruleset (repo admin); optionally delete the old drafts (v9.8, v9.0, v7.6, v7.5, nightly-20261126). Do not run complete-milestone for v11.6 until this phase is merged.

### Phase 652: Version SSOT & Build Identity
**Goal**: One version scheme (`0.7.0-dev < 0.7.0-nightly.* < 0.7.0-rc.N < 0.7.0 < 0.8.0-dev`) flows from `Cargo.toml` to every artifact, and every binary can say exactly which commit it was built from.
**Depends on**: Phase 650, Phase 651
**Requirements**: VER-01, VER-02, VER-03, VER-04, VER-05
**Success Criteria** (what must be TRUE):
  1. `ssot_probe` on `main` reports `0.7.0-dev` consistently across the workspace version, path-dependency pins, every `Plugin.toml`, the Tauri config, and `clients/*` with zero mismatches, and `release-prepare` dry runs in `rc`, `release`, and `post-release` modes each produce a diff that moves exactly those files and nothing else.
  2. A binary built from a shallow (`fetch-depth: 1`) CI checkout and one built from a full clone report the same `X.Y.Z[-pre]+build.N (GITHASH)` string (N computed once at full depth and passed in), and the release gate exits non-zero when any shipped binary reports `build.dev`.
  3. One unit-tested comparison asserts `0.7.0-dev < 0.7.0-nightly.20261211 < 0.7.0-rc.1 < 0.7.0 < 0.8.0-dev`, and a version requirement matches prerelease versions on core `major.minor.patch`.
  4. Running the plugin host against fixture plugins shows: a stable/RC plugin whose version equals the host ignoring `+build` loads; a nightly plugin loads only in the same nightly; a local `-dev` mismatch loads with a warning rather than a refusal.
  5. A throwaway Windows bundle build with the documented numeric mapping produces an MSI for a stable version, nightlies produce archives only, and the mapping is documented in-repo.
**Plans**: TBD
**Research**: None (in-repo); the throwaway Tauri/WiX bundle in criterion 5 settles the prerelease and fourth-field rules.
**User-only**: Confirm the plugin-compat policy (default: lockstep with warn-only for local `-dev`).

### Phase 653: Build Graph Repair
**Goal**: Release artifacts build exactly once per (target, package) in glibc-safe containers inside the 180-minute cap, and installers, bundles, and GUI sidecars consume those artifacts instead of rebuilding.
**Depends on**: Phase 652
**Requirements**: BUILD-01, BUILD-02, BUILD-03, BUILD-04
**Success Criteria** (what must be TRUE):
  1. Linux `vox`, plugin `.so`, and GUI binaries built in `ubuntu:22.04` pass a GLIBC symbol gate (max `GLIBC_` symbol <= 2.35), the gate fails on a deliberately newer-glibc fixture, and the produced `vox --version` runs in a bare `ubuntu:22.04` container.
  2. A complete build run over all targets and packages finishes green with every job under 180 minutes, each (target, package) built once, and the MSI/DEB/brew/bundle/GUI-sidecar jobs downloading artifacts (their logs contain no `cargo build` of `vox-cli`).
  3. The CUDA plugin builds in an `nvidia/cuda:*-devel-ubuntu22.04` container, and the CI `ldd` gate shows `libcuda.so.1` as its only non-system dependency (the gate fails on a fixture with an extra dependency).
  4. `x86_64-apple-darwin` either builds green under the cap (job duration shown) or is removed from the release matrix, manifest inputs, and docs with a visible note; the decision is recorded.
**Plans**: TBD
**Research**: YES (CUDA arch list and driver floor, Intel macOS timing and `macos-15-intel`, Metal on hosted VMs, dist-cache budget against the 10 GB Actions limit).
**User-only**: Decide Intel macOS scope (build under the cap vs drop for 0.7.0).

### Phase 654: Release Manifest, voxup Installer & cargo Install Paths
**Goal**: A single machine-readable manifest per release drives voxup and the install scripts, so a user can install any tier, ML variant, and version on Linux, macOS, and Windows, and `cargo install --git` works.
**Depends on**: Phase 652; Phase 653 supplies real artifacts (work may start on a fixture while 653 is in progress)
**Requirements**: INST-01, INST-02, INST-03, INST-04, INST-05, CARGO-01
**Success Criteria** (what must be TRUE):
  1. `vox ci release-manifest` produces `release-manifest.json` (assets per OS x arch, sha256, size, tier membership, valid ML backends, min voxup) and the one `checksums.txt` derived from it, from a real artifact set; the output validates against the schema in `contracts/distribution/`, and every listed sha256 and size matches the file bytes.
  2. On clean Linux, macOS, and Windows runners with a fresh HOME, `voxup install --tier minimal|default|full --ml none|cpu|metal|cuda|auto` installs from a staged release directory of real CI-built artifacts and `vox --version` runs; invalid tier/ML/OS combinations are refused with an explanation. (The same proof against the published release is Phase 655, PIPE-02.)
  3. Against a releases fixture holding stable, rc, and nightly entries across more than one API page, `voxup install --version <semver>` and `--channel stable|nightly` resolve correctly and stable never resolves to a prerelease; `voxup list`, `default`, `update --check`, and `uninstall` work; voxup refuses to self-update a package-manager install.
  4. `install.sh` and `install.ps1`, run on a clean runner, only bootstrap voxup and delegate to it; the default tier installs from the staged directory with no logic beyond the bootstrap.
  5. On a clean runner with an empty `CARGO_HOME`, `cargo install --git https://github.com/vox-foundation/vox --rev <sha> --locked vox-cli` and the same for `voxup` build and run `--version`; the `--tag` form is re-run in Phase 655. `cargo binstall` metadata is present on both crates (live proof in Phase 655, CARGO-02).
**Plans**: TBD
**Research**: Moderate (can `vox plugin install` run non-interactively with a plugin-dir override, which shapes the voxup flow).
**User-only**: None.

### Phase 655: Orchestrated Pipeline & Unsigned v0.7.0-rc.1
**Goal**: One `release.yml` takes a tag to a verified, attested, human-published, unsigned `v0.7.0-rc.1`, and anyone can install it from GitHub on a clean machine.
**Depends on**: Phase 653, Phase 654
**Requirements**: PIPE-01, PIPE-02, PIPE-03, BUILD-05, CARGO-02
**Success Criteria** (what must be TRUE):
  1. Pushing `v0.7.0-rc.1` (from a `release-prepare rc` PR) runs a single `release.yml` through build, manifest, attest, draft, and smoke-draft, and stops at a draft release; after a human clicks Publish, smoke-public runs, and the run graph shows each stage in that order.
  2. Rehearsal runs with, in turn, one required asset, the SBOM, and `checksums.txt` withheld each fail at the manifest gate and leave nothing publishable; no `continue-on-error` remains in any release workflow.
  3. After publish, the clean-runner matrix (3 tiers x Linux/macOS/Windows, `.deb` on ubuntu 22.04 and 24.04, MSI silent install/uninstall where the VER-05 mapping ships one, anonymous downloads, fresh HOME) is green against the published release, and each job log shows `vox --version` equal to `0.7.0-rc.1+build.N (GITHASH)`.
  4. `gh attestation verify` passes for a downloaded binary and for the SBOM against the repository identity (build provenance and SBOM attestations).
  5. On a clean runner, `cargo binstall voxup` and `cargo binstall vox-cli` fetch the prebuilt binaries from the rc.1 release without compiling, and `cargo install --git ... --tag v0.7.0-rc.1` for `vox-cli` and `voxup` builds and runs.
**Plans**: TBD
**Research**: None beyond verifying GitHub event semantics (draft publish firing `release`, `workflow_dispatch(tag)` reruns) during the rehearsal.
**User-only**: Click Publish on the rc.1 draft; decide the immutable-releases setting (check it first; enable only after the promote path has run once); provide the GitHub App or PAT used by `release-prepare` PRs. RC and nightly stay unsigned, so no signing secrets are needed here.

### Phase 656: Distribution Channels Rehearsed on rc.1
**Goal**: Package-manager and container users can install the RC from the Foundation's Homebrew tap, Scoop bucket, and ghcr image, and the irreversible channels (crates.io, winget) are rehearsed so the v0.7.0 publish holds no surprises.
**Depends on**: Phase 655
**Requirements**: CHAN-01, CHAN-02, CHAN-04
**Success Criteria** (what must be TRUE):
  1. On a clean macOS runner (and Linux via Homebrew), `brew install vox-foundation/<tap>/<formula>` installs the CI-rendered formula for rc.1 and `vox --version` matches the release (formula only; cask withheld until notarization).
  2. On a clean Windows runner, `scoop bucket add` plus `scoop install vox` installs rc.1 and `vox --version` matches.
  3. From an unauthenticated runner, `docker run --rm ghcr.io/vox-foundation/vox:0.7.0-rc.1 vox --version` prints the rc.1 version.
  4. Rehearsal for Phase 661 (CARGO-03): from the rc tag checkout, all 9 voxup-closure crates pass `cargo publish --dry-run` in dependency order, and `cargo install voxup --locked` in an empty `CARGO_HOME` succeeds from the packaged `.crate` set through a local-registry source replacement; `publish = false` is the default and a metadata gate runs on PRs.
  5. Rehearsal for Phase 661 (CHAN-03): the Komac-generated `VoxFoundation.Vox` manifests pass `winget validate` and `winget install --manifest` of the rc.1 installer on a clean Windows runner (no PR submitted yet).
**Plans**: TBD
**Research**: Light (Homebrew formula name `vox` vs `voxlang` collision and tap name; whether an aarch64-linux leg is cheap enough for multi-arch ghcr).
**User-only**: Create `vox-foundation/homebrew-vox` and `vox-foundation/scoop-vox`; `HOMEBREW_TAP_TOKEN` (tap-only fine-grained PAT or App); set the ghcr package public after the first push; stage the crates.io owner team and scoped `CARGO_REGISTRY_TOKEN` (needed by Phase 661); fork `winget-pkgs` and create `WINGET_TOKEN`.

### Phase 657: voxlang.org Auto-Deploy, Versioned Docs & Drift Gate
**Goal**: Publishing a release updates voxlang.org by itself, every docs page states which Vox version it describes, and a gate proves the docs match the binary users can actually download.
**Depends on**: Phase 655 (needs a published release and the manifest); Phase 654
**Requirements**: SITE-01, SITE-02, SITE-03, SITE-04
**Success Criteria** (what must be TRUE):
  1. `gh run list --workflow docs-deploy.yml --event release` shows a successful run triggered by a real `release: published` event (not `workflow_dispatch`), after which `curl` against voxlang.org returns the new version string, with no manual step.
  2. `https://voxlang.org/download`, opened in a browser, lets a user pick OS x tier x ML backend x version, rendered at build time from `release-manifest.json`, with copy-ready install commands; `/install.sh` and `/install.ps1` return HTTP 200 with content identical to the repo scripts.
  3. Docs pages show the version badge and the latest-vs-older banner, pages with `since:`/`until:` frontmatter render accordingly, and a PR that hardcodes a version literal in an install snippet fails the lint while generated snippets pass.
  4. The drift gate installs the published binary on a clean runner, fails a PR that documents a command or flag the binary lacks (honoring `since:`), and passes on clean `main`; it also runs on a schedule.
**Plans**: TBD
**Research**: Light (the `../voxlang.org` sync mechanism was not found in this repo; prefer a single deploy path from this repo).
**User-only**: Fire a real release event for criterion 1 (re-publish the rc.1 draft if immutable releases is still off, or publish rc.2); a cross-repo dispatch token only if `../voxlang.org` remains a separate deploy target.
**UI hint**: yes

### Phase 658: Nightly Channel
**Goal**: Nightlies are a real, safe distribution channel: published as prereleases, pruned by a guarded job, installable with voxup, and invisible to stable users.
**Depends on**: Phase 655; Phase 654 (the stable-resolution fix must be live before nightly publishing is enabled)
**Requirements**: NIGHT-01, NIGHT-02, NIGHT-03
**Success Criteria** (what must be TRUE):
  1. A scheduled or dispatched nightly run publishes a non-draft prerelease tagged `nightly-YYYYMMDD` built by the same reusable build stage as releases, and its binary reports `0.X.0-nightly.YYYYMMDD+build.N (GITHASH)`.
  2. The prune job in dry-run prints exactly the delete set (keeps the newest 14 plus the first nightly of each of the last 3 months), refuses any tag not matching `^nightly-[0-9]{8}$` or any non-prerelease, and a real run leaves every `vX.Y.Z` tag and release untouched (tag list identical before and after).
  3. On a clean runner `voxup install --channel nightly` installs the newest nightly, while `voxup install --channel stable` with nightlies and an rc published never installs a prerelease (before v0.7.0 exists it reports that no stable release is available).
**Plans**: TBD
**Research**: None.
**User-only**: None.

### Phase 659: Signing (accounts-gated)
**Goal**: Shipped macOS and Windows artifacts are signed (macOS also notarized) on real runs, without ever having blocked the unsigned RC.
**Depends on**: Phase 655 (signing hook point in `release.yml`) and user-provisioned Apple and Azure accounts; may execute any time after 655 once accounts exist
**Requirements**: SIGN-01, SIGN-02, SIGN-03
**Success Criteria** (what must be TRUE):
  1. On a signed rehearsal run, `codesign --verify --strict --deep` passes on the macOS CLIs, every plugin dylib, and the Axis app and dmg; `xcrun notarytool log` shows `Accepted`; `spctl -a -vv` and `xcrun stapler validate` pass on the dmg/app; and a signed `vox` loads a signed plugin.
  2. `signtool verify /pa /v` passes (with a countersigned timestamp) on the Windows exes, dlls, and installers, and `checksums.txt` and the manifest hash the signed bytes.
  3. A rehearsal run with signing secrets withheld fails at the signing precheck when given a stable-tag input and proceeds unsigned when given an rc or nightly input.
**Plans**: TBD
**Research**: YES (Azure Artifact Signing eligibility and signer region, entitlements/JIT needs of the wasm runtime, library-validation ADR).
**User-only**: Apple Developer enrollment (Individual now; a later move to the Foundation changes the Team ID), Developer ID Application certificate, App Store Connect API key, `APPLE_*` secrets in environment `release-signing`; Azure subscription, `Microsoft.CodeSigning` provider, Artifact Signing account, portal-only identity validation, certificate profile, OIDC app registration and federated credential; create the `release-signing` GitHub Environment (tags only). Paused by the user until accounts are ready; fallbacks are SignPath Foundation or an OV certificate on an HSM.

### Phase 660: GPU Smoke on NVIDIA Hardware
**Goal**: The CUDA plugin shipped in the RC is verified on real NVIDIA hardware, and the evidence is part of the repo and the release manifest.
**Depends on**: Phase 655 (published RC CUDA plugin); Phase 653 (documented arch list and driver floor)
**Requirements**: GPU-01
**Success Criteria** (what must be TRUE):
  1. On the user's NVIDIA machine, after `voxup install --tier full --ml cuda` from a published RC, `gpu-smoke.vox` run with `vox run` exits 0 and reports the detected GPU and a CUDA kernel executed. (`gpu-smoke.vox` was not found under `scripts/` at roadmap time; locating or authoring it is part of this phase.)
  2. An evidence JSON (GPU model, driver, CUDA runtime, plugin version and hash, result) is committed to the repo and referenced from `release-manifest.json`; the manifest generator test fails if a manifest claims CUDA verified without that file.
**Plans**: TBD
**Research**: None.
**User-only**: Run the smoke test on the NVIDIA machine and hand back (or commit) the evidence JSON. Fallback if the machine is unavailable: the docs and manifest say CUDA is "built, not hardware-verified" and GPU-01 is descoped by an explicit user decision.

### Phase 661: Cut v0.7.0, Stable-Only Publishes & Post-Release Bump
**Goal**: v0.7.0 is publicly installable from GitHub, crates.io, winget, and every rehearsed channel, proven by live installs, and `main` moves on to `0.8.0-dev`.
**Depends on**: Phase 656, Phase 657, Phase 658, Phase 659, Phase 660 (or an explicit, recorded user decision to descope the unsigned or GPU items, which requires the user to amend SIGN-03 or GPU-01)
**Requirements**: PIPE-04, CARGO-03, CHAN-03, VER-06
**Success Criteria** (what must be TRUE):
  1. `v0.7.0` is tagged from a merged `release-prepare release` PR, the pipeline stages a draft that passes smoke-draft, and after the human Publish the full Phase 655 clean-runner matrix passes against the published `v0.7.0`; the Homebrew, Scoop, and ghcr installs re-run green at 0.7.0, `latest` points at the release, and `voxup install --channel stable` resolves 0.7.0.
  2. `cargo install voxup --locked` in an empty `CARGO_HOME` installs 0.7.0 from crates.io and `voxup --version` runs; all 9 closure crates are visible on crates.io at 0.7.0.
  3. The Komac-generated `VoxFoundation.Vox` 0.7.0 PR to `microsoft/winget-pkgs` shows green validation checks (moderator merge is non-blocking; a scheduled follow-up check is recorded).
  4. A `release-prepare post-release` PR merges, `ssot_probe` reports `0.8.0-dev` everywhere, and the next nightly reports `0.8.0-nightly.YYYYMMDD+build.N`.
**Plans**: TBD
**Research**: None.
**User-only**: Click Publish on the v0.7.0 draft; first crates.io publish with the scoped token, then trusted-publisher setup for each crate (UI only) and token deletion; GitHub Environments with required reviewers for `crates-io` and winget; the first manual `komac new` for `VoxFoundation.Vox`; the explicit unsigned or no-GPU-evidence decision if Phase 659 or 660 is not finished.

## Progress

**Execution Order:**
Phases execute in numeric order: 650 -> 651 -> 652 -> ... -> 661. Permitted overlaps: 651 may land while 650 is in progress (it is the only release-adjacent work allowed before 650 is green); 654 may start on a fixture while 653 is in progress; 656, 657, and 658 are independent of each other once 655 has published rc.1; 659 and 660 are gated by user accounts and hardware and may run earlier than their number once 655 is done.

| Phase | Plans Complete | Status | Completed |
|-------|----------------|--------|-----------|
| 650. Nightlies Green | - | Pending triage | - |
| 651. Tag Namespace & Release-Trigger Safety | #789 | Implemented | 2026-12-13 |
| 652. Version SSOT & Build Identity | #789 | Implemented (`0.7.0`) | 2026-12-13 |
| 653. Build Graph Repair | #800, #808, #813 | Implemented | 2026-12-15 |
| 654. Release Manifest, voxup Installer & cargo Install Paths | #789 | Implemented | 2026-12-13 |
| 655. Orchestrated Pipeline & Unsigned v0.7.0-rc.1 | #789, #810, #815 | Implemented (`v0.7.0-rc.1..4`) | 2026-12-16 |
| 656. Distribution Channels Rehearsed on rc.1 | #804..#807 | Implemented | 2026-12-15 |
| 657. voxlang.org Auto-Deploy, Versioned Docs & Drift Gate | - | In Progress | - |
| 658. Nightly Channel | - | In Progress | - |
| 659. Signing (accounts-gated) | - | Blocked (accounts) | - |
| 660. GPU Smoke on NVIDIA Hardware | - | Blocked (NVIDIA HW) | - |
| 661. Cut v0.7.0, Stable-Only Publishes & Post-Release Bump | - | Not started | - |

## Requirement Coverage

43/43 v1 requirements mapped to exactly one phase (full table in `REQUIREMENTS.md` Traceability).

| Phase | Requirements | Count |
|-------|--------------|-------|
| 650 | NIGHTLY-01 | 1 |
| 651 | TAG-01, TAG-02, TAG-03, TAG-04 | 4 |
| 652 | VER-01, VER-02, VER-03, VER-04, VER-05 | 5 |
| 653 | BUILD-01, BUILD-02, BUILD-03, BUILD-04 | 4 |
| 654 | INST-01, INST-02, INST-03, INST-04, INST-05, CARGO-01 | 6 |
| 655 | PIPE-01, PIPE-02, PIPE-03, BUILD-05, CARGO-02 | 5 |
| 656 | CHAN-01, CHAN-02, CHAN-04 | 3 |
| 657 | SITE-01, SITE-02, SITE-03, SITE-04 | 4 |
| 658 | NIGHT-01, NIGHT-02, NIGHT-03 | 3 |
| 659 | SIGN-01, SIGN-02, SIGN-03 | 3 |
| 660 | GPU-01 | 1 |
| 661 | PIPE-04, CARGO-03, CHAN-03, VER-06 | 4 |

## Roadmap Decisions (flagged for the user)

- **crates.io is not a standalone phase.** A stable `0.7.0` can only be published from the `v0.7.0` tag, so CARGO-03 closes in Phase 661. All crates.io readiness (publish-list reconcile to the 9-crate closure, metadata gate, ordered dry-run, local-registry install rehearsal) lands before the tag: reconcile in Phase 654, rehearsal in Phase 656. If you prefer crates.io to publish a `0.7.0-rc.1` closure early, say so and a dedicated phase is split out of 656.
- **Stable-only irreversible channels close in Phase 661.** CARGO-03 (crates.io), CHAN-03 (winget), PIPE-04, and VER-06 all require a stable tag. Phases 654-656 rehearse everything reversible against rc.1.
- **Signing vs the final cut.** SIGN-03 hard-fails stable tags without signing secrets, so Phase 661 cannot run until Phase 659 is done unless the user records an explicit decision to cut unsigned (an amendment to SIGN-03). Signing never blocks the RC (Phases 655-658).
- **INST-02 and INST-05 proof split.** Phase 654 proves install mechanics on real CI-built artifacts via a staged release directory; the same matrix against the published release is PIPE-02 in Phase 655. CARGO-01 is proven at a pinned git rev in 654 and re-run with `--tag v0.7.0-rc.1` in 655; CARGO-02 needs a published release, so it closes in 655.
- **`gpu-smoke.vox` does not exist under `scripts/`** at roadmap time; Phase 660 locates or authors it.
- **Single-requirement Phase 660** is kept separate (not folded into 661) because it is gated on a user-only hardware action with a documented fallback.

---
*Roadmap created: 2026-12-11*
