# Technology Stack - v11.6 First Public Release (Vox v0.6.0 distribution)

**Project:** Vox (vox-foundation/vox), milestone v11.6
**Researched:** 2026-12-11
**Mode:** Ecosystem, subsequent milestone. Covers only NEW capabilities.
**Overall confidence:** MEDIUM-HIGH. Versions were checked against GitHub/npm APIs on 2026-12-11. Two items are LOW and flagged (Azure organization-validation eligibility; MSI/Tauri prerelease mapping details).

Method note: action and tool versions come from `gh api .../releases/latest` and `npm view` (authoritative, HIGH). Behavioral claims come from official docs where fetched (HIGH) and from search snippets otherwise (MEDIUM). I did not use the `research-plan` cache seam; I called WebSearch/WebFetch/gh/npm directly.

---

## 0. Headline findings (read these first)

1. **`ubuntu-latest` is now Ubuntu 26.04** (GitHub rolled it out 2026-10-19 to 2026-11-19; the failed v9.8 run logs show `26.04.1 LTS`). Every Linux binary built on `ubuntu-latest` now links glibc 2.43 and will not start on Ubuntu 22.04/24.04 or Debian 12. This is a release-blocker the survey did not list. Fix: build Linux release artifacts inside a pinned `ubuntu:22.04` container (glibc 2.35).
2. **The CUDA failure was not a Jimver bug.** `sudo apt-get install cuda-12-4` exited 100 because NVIDIA's apt repo for Ubuntu 26.04 has no CUDA 12.4. The fix is the same container idea: `nvidia/cuda:12.6.3-devel-ubuntu22.04` (tag verified to exist on Docker Hub). Drop Jimver for release builds.
3. **The Intel mac job is not an Intel problem.** `aarch64-apple-darwin` also took 2h55m (01:47 to 04:42) on a 3-core M1; the x86_64 cross-compile on the same 3-core runner crossed the 180-min cap. The cause is `ci release-build --package all` (fat-LTO core and plugins in one job) on 3 cores. And `release-installers.yml::publish-macos-brew` rebuilds `vox-cli` with fat LTO a second time. Fix is sharding plus de-duplication; `macos-15-intel` (4 vCPU, 14 GB, last Intel image) is a secondary lever.
4. **`profiles.v1.yaml` `publish.crates` is incomplete.** The real closure of `voxup` + SDK is 9 crates: `vox-crypto`, `vox-bounded-fs`, `vox-mesh-types`, `vox-scaling-policy`, `vox-secrets`, `voxup`, `vox-plugin-types`, `vox-plugin-api`, `vox-plugin-sdk` (from `cargo tree`). The list lacks `vox-bounded-fs`, `vox-mesh-types`, `vox-scaling-policy`, `vox-secrets`, so `cargo publish -p voxup` would fail.
5. **crates.io trusted publishing cannot create a crate.** The first publish of each of the 9 crates needs a one-time API token (`publish-new`); trusted publishing is configured afterwards per crate. This is a user-only action. After setup, enable "enforce trusted publishing" per crate and delete the token.
6. **`voxup install` currently selects the release with max `published_at` including prereleases** (`crates/voxup/src/channel.rs::fetch_latest`). Once nightlies are published as prereleases, stable installs would resolve to a nightly. Must change to "highest stable semver, `prerelease == false`" before any nightly is published.
7. **GITHUB_TOKEN-created events do not trigger other workflows** (except `workflow_dispatch`/`repository_dispatch`). A release published by a workflow will not fire `release: published` consumers (`bundle-release.yml`, docs deploy). Design: draft assembled by CI, a human clicks Publish (fires `release: released`), which fans out to all channels. That satisfies "publishing is deliberate" and "no manual step after publishing".
8. **`starlight-versions` is not stale.** npm shows 0.10.2 published 2026-10-30, 12+ releases in 2026, peer `@astrojs/starlight >=0.39.0` (docs-astro is on ^0.42; latest is 0.43.2). The Features researcher's "stale since Feb 2025" claim is wrong about the package (the GitHub repo `pushed_at` is also 2026-10-30). I still recommend NOT adopting it for v0.6.0, for a different reason: it is a folder-copy snapshotter and docs/src has 933 non-archive pages (51 MB) feeding `docs-astro` via `setup-content.mjs`. See section 12.

---

## 1. Recommended additions (verified versions)

### CI actions and tools to ADD

| Tool / Action | Version (2026-12-11) | Purpose | Why |
|---------------|----------------------|---------|-----|
| `rust-lang/crates-io-auth-action` | v1.0.6 | Mint short-lived crates.io token from GitHub OIDC | The official trusted-publishing path; replaces a long-lived `CARGO_REGISTRY_TOKEN` |
| `cargo publish --workspace` / `-p a -p b` | Cargo bundled with toolchain 1.98.1 | Ordered multi-crate publish | Built into cargo (stable since 1.90); no `cargo-release`/`release-plz` needed |
| `cargo-binstall` metadata (`[package.metadata.binstall]`) | binstall v1.29.0 | `cargo binstall voxup` / `--git` for vox-cli | Pure Cargo.toml metadata, no new workflow |
| `Azure/artifact-signing-action` | v2.0.0 (2026-05-14) | Windows Authenticode via Artifact Signing | Same repo and release as `azure/trusted-signing-action@v2` (renamed). Switch the name; behavior is unchanged |
| `azure/login` | v3.1.0 | OIDC federated login to Azure | Removes `AZURE_CLIENT_SECRET`; required by the action's recommended mode |
| `artifact-signing-cli` (crate) | latest via `cargo install --locked` | Tauri `bundle.windows.signCommand` | Tauri's documented Artifact Signing hook (replaces `trusted-signing-cli`); signs inner exe AND installer |
| `apple-actions/import-codesign-certs` | v7.2.0 | Import Developer ID .p12 into a temp keychain | For signing the bare CLI binaries and plugin dylibs outside tauri-action |
| Xcode tools (`codesign`, `xcrun notarytool`, `xcrun stapler`) | preinstalled on macos runners | Sign, notarize, staple | Native, supported; macOS runners are needed for Tauri anyway |
| `docker/login-action` | v4.8.0 | GHCR login | Standard |
| `docker/metadata-action` | v6.2.0 | Tags/labels (semver, `latest` only for stable) | Standard |
| `docker/setup-buildx-action` | v4.4.1 | Buildx | Standard |
| `docker/build-push-action` | v7.4.0 | Multi-arch push | Standard; no QEMU needed (see section 6) |
| `russellbanks/Komac` binary | v2.17.2 | `komac update ... --submit` to winget-pkgs | Maintained; cross-platform; `update` is non-interactive |
| `Homebrew/actions/setup-homebrew` | `@main` (date-tagged rolling releases; latest 2026.12.07.1) | brew audit/install test in the tap repo | Official |
| `actions/attest` | v4.2.2 | Optional: build provenance for release assets and the GHCR image | Cheap supply-chain evidence; no new secrets (uses OIDC). Optional, not a dependency of anything else |
| `Swatinem/rust-cache` | v2.9.3 (already used) | Warm dist-profile cache from scheduled nightly on `main` | Tags can restore default-branch caches; see section 9 |

### Container images to ADD (build jobs)

| Image | Purpose | Why |
|-------|---------|-----|
| `ubuntu:22.04` (job `container:`) | Linux release builds (core, GUI deb/AppImage inputs, oratio, cpu plugin) | Pins glibc 2.35 independent of runner-image drift |
| `nvidia/cuda:12.6.3-devel-ubuntu22.04` | `mens-candle-cuda` plugin build | No GPU needed to compile; same glibc floor; toolkit is in the image, so no 30-min network install and no apt-repo-for-new-Ubuntu breakage. 12.6.x keeps the minimum driver requirement lower than 12.9/13.x |
| `debian:bookworm-slim` / `ubuntu:22.04` (runtime base for ghcr) | Final image | Must be glibc >= 2.35 (bookworm is 2.36, OK) |

### REMOVE / REPLACE

| Current | Action | Why |
|---------|--------|-----|
| `Jimver/cuda-toolkit@v0.2.36` (release-binaries.yml) | Replace with the nvidia/cuda container | Failed at `apt-get install cuda-12-4` on 26.04 |
| `azure/trusted-signing-action@v2` (release-gui.yml) | Rename to `Azure/artifact-signing-action@v2`; replace client secret with OIDC | Rename, and secrets-free auth |
| `release-installers.yml::publish-macos-brew` (fat-LTO rebuild, uploads only an artifact) | Delete the build; replace with a tap-update job consuming release artifacts | Duplicate 3-hour compile; never reached a tap (comment in file admits it) |
| `release-installers.yml` `build-windows-msi` / `build-linux-deb` rebuilds | Make them consume the `release-binaries` artifacts (package only) | Same duplication; this is the structural fix for timeouts |
| `on: push: tags: v*` in release-binaries / release-installers / release-gui / version-tag-guard | Narrow to `'v[0-9]+.[0-9]+.[0-9]+'` and `'v[0-9]+.[0-9]+.[0-9]+-*'`; move GSD tags to `milestone-vX.Y` | Root cause of "no release ever published". `+` after a character class is valid GitHub filter syntax (MEDIUM: verify with a throwaway tag) |
| `draft: true` hard-coded in release-binaries/-installers/-gui | Single orchestrator keeps the release a draft until the human click; nightly publishes non-draft prerelease | Decisions 1, 12 |

---

## 2. Version scheme and build numbers (scope items 10-13)

### Scheme (SemVer 2.0 precedence, verified by hand)

| Kind | `Cargo.toml` / `CARGO_PKG_VERSION` | `vox --version` | Git tag | Published to |
|------|------------------------------------|------------------|---------|--------------|
| Stable | `0.7.0` | `0.7.0+build.N (abc1234)` | `v0.7.0` | GitHub Release, crates.io, all channels |
| Release candidate | `0.7.0-rc.1` | `0.7.0-rc.1+build.N (hash)` | `v0.7.0-rc.1` | GitHub prerelease (never `latest`); crates.io optional |
| Nightly | `0.7.0-nightly.YYYYMMDD` (CI-rewritten) | `0.7.0-nightly.20261211+build.N (hash)` | `nightly-YYYYMMDD` (NOT `v*`) | GitHub prerelease, non-draft; never crates.io |
| Dev (main) | `0.7.0-dev` | `0.7.0-dev+build.N (hash)` (add `-dirty` for dirty trees) | none | source builds only |

Ordering: `0.6.0 < 0.7.0-dev < 0.7.0-nightly.* < 0.7.0-rc.1 < 0.7.0` (prerelease identifiers compare lexically: `dev` < `nightly` < `rc`; numeric `YYYYMMDD` compares numerically). `+build.N` is metadata and ignored by precedence, which is correct: it is informational, ordering comes from the prerelease date.

### How to implement with what the repo already has

- **One source of truth = existing `ssot_probe --write`** (`cargo run -p vox-cli-ci --example ssot_probe -- <version> --write`, already used by `release-prepare.yml`). It restates the version across `[workspace.package]`, the 34 `version = "0.6.0"` path-dep pins in root `Cargo.toml`, `Plugin.toml`, and `clients/*` npm. Reuse it:
  - After tagging v0.6.0, a "start-dev" PR runs it with `0.7.0-dev`.
  - The nightly job runs it in its throwaway checkout with `0.7.0-nightly.YYYYMMDD` before building, so `CARGO_PKG_VERSION`, `Plugin.toml` (the `load_code_plugin` equality check) and the voxup manifest all agree with zero new code paths.
- **Path-dep version pins must move with the workspace version.** A path dep with `version = "0.6.0"` will not resolve against `0.7.0-dev`. `ssot_probe` already handles this ("restates"); confirm the `-dev` flow by running `cargo metadata` in CI (a cheap gate).
- **Compat check:** keep `load_code_plugin` strict for stable (exact), but compare only `MAJOR.MINOR.PATCH` core plus channel for dev/nightly (so `0.7.0-dev` source builds can load a `0.7.0-nightly` plugin only if same core). Needs a small semver-aware function in `vox-plugin-host`. HIGH value, low LoC.
- **Build numbers in shallow clones:** `vox-build-meta` already returns `"dev"` in shallow clones (honest, correct). Do not weaken it. Instead compute the number ONCE in the workflow's first job (a full-history or blobless fetch: `git fetch --unshallow --filter=blob:none`, then `git rev-list --count HEAD`; currently 7275 commits) and export `VOX_BUILD_NUMBER` + `VOX_GIT_HASH` as job outputs consumed by every matrix leg. Benefits: every artifact in a release shares one number, legs can keep fast shallow checkouts, no per-leg `fetch-depth: 0`. Add `VOX_GIT_HASH` env override symmetric to `VOX_BUILD_NUMBER` (for source tarballs/packagers) in `vox-build-meta`.
- Do NOT use `GITHUB_RUN_NUMBER` (per-workflow counter, not comparable across workflows or repos).
- **crates.io semantics:** `cargo install voxup` ignores prereleases unless `--version` is explicit. Publish only `vX.Y.Z` (and optionally `-rc.N`). Never publish `-dev` or `-nightly`.

### Tauri / MSI / macOS prerelease mapping (MEDIUM; verify in the phase)

- Tauri's `WixConfig.version` doc (fetched): third and fourth fields max 65535. Windows Installer only compares the first three fields for upgrades, so MSI cannot order nightlies. A prerelease semver like `0.7.0-nightly.20261211` cannot be an MSI ProductVersion (`20261211 > 65535`, and Tauri rejects non-numeric prerelease for `msi`, from memory, not re-verified).
- **Rule:** ship MSI only for stable tags. Nightly/dev GUI builds ship NSIS `.exe` (accepts semver strings) plus portable zip, and override the bundle version at build time: `tauri build --config '{"version":"0.7.0"}'` for the numeric core, with the build number carried in `bundle.macOS.bundleVersion` / `wix.version = "0.7.0.<N>"` where needed. `CFBundleShortVersionString` must be three integers.
- The CLI MSI (`cargo-wix`, `vox-cli-0.6.0-x86_64.msi`) follows the same rule: stable only.

---

## 3. crates.io publish (voxup closure + plugin SDK)

**Recommendation: keep `release-prepare.yml` + git-cliff; do NOT adopt release-plz or cargo-release.**
Why: the workspace is lockstep (one `[workspace.package]` version, 144 crates, only 9 publishable). release-plz/cargo-release are per-crate-bump tools that would fight git-cliff's computed version, the `ssot_probe` restatement, and the "GSD tags vs release tags" namespace. `release-plz` is current (action v0.5.149, release-plz 0.5.0 on 2026-12-03) but solves a problem we do not have. `cargo publish --workspace` (or explicit `-p`) already sorts by dependency order.

### Publish set and order (leaf-first; `cargo publish` sorts, but keep list explicit)

1. `vox-crypto`, `vox-bounded-fs`, `vox-mesh-types`, `vox-scaling-policy`, `vox-plugin-types`
2. `vox-secrets` (needs bounded-fs, crypto), `vox-plugin-api` (needs plugin-types)
3. `vox-plugin-sdk` (needs plugin-api), `voxup` (needs secrets, mesh-types, scaling-policy)

Action items:
- Fix `crates/voxup/profiles.v1.yaml` `publish.crates` to include the four missing crates; `distribution_parity.rs` already guards drift, update it first (TDD, per repo policy).
- Every one of the 9 needs `description`, `license`, `repository`, `readme`, `keywords` (crates.io requires description + license); the other 135 crates need `publish = false` (only 34 currently carry it). Safer: set `publish = false` via a workspace-wide default and opt-in for the 9. `vox ci` gate: assert `cargo metadata` publishable set == `publish.crates`.
- Run `cargo publish --workspace --dry-run`-equivalent per crate (`cargo package -p <crate> --locked`) on every PR touching those crates (cheap, 9 crates, under the 30-min cap). Packaged-tarball failures (missing files, path deps without `version`) are the classic first-publish blowup.
- `cargo-semver-checks` is NOT needed for 0.x first publish.

### Auth: trusted publishing (OIDC), with a one-time token bootstrap

| Step | Who | Detail |
|------|-----|--------|
| 1. Create a scoped token (scopes `publish-new`, `publish-update`, crate pattern `vox-*,voxup`) | USER | crates.io account that will own the crates (ideally an org/team owner, not a personal account) |
| 2. First publish of all 9 crates with that token | agent, after user adds secret `CARGO_REGISTRY_TOKEN` | Trusted publishing cannot do the first publish (official Rust blog 2025-07 and 2026-01: "publish your first release manually") |
| 3. Per crate: Settings > Trusted Publishing > add GitHub repo `vox-foundation/vox`, workflow file `release-crates.yml`, environment `crates-io` | USER (9 times; no API) | |
| 4. Switch workflow to `crates-io-auth-action@v1.0.6` + `permissions: id-token: write`; enable "enforce trusted publishing" per crate; delete the token | agent + USER | Enforce mode disables token publishing entirely (Rust blog 2026-01-21) |

Constraints discovered: trusted publishing is blocked from `pull_request_target` and `workflow_run` triggers (2026-01 update). So the crates job must live in a workflow triggered by `release: [released]`, `push: tags`, or `workflow_dispatch` - never chained via `workflow_run`. Put it behind a GitHub Environment `crates-io` with required reviewers; that is the "deliberate publish" gate. Reusable-workflow callers: register the top-level caller workflow filename (MEDIUM; verify that `job_workflow_ref` matching behaves as expected on the first real run, otherwise keep the publish job inline in `release-crates.yml`).

---

## 4. cargo-binstall for GitHub-hosted binaries

Add `[package.metadata.binstall]` to:
- `crates/voxup/Cargo.toml` (published, so `cargo binstall voxup` works from crates.io)
- `crates/vox-cli/Cargo.toml` (not on crates.io; users run `cargo binstall --git https://github.com/vox-foundation/vox vox-cli`, MEDIUM: confirm `--git` resolution against a 144-crate workspace in the phase)

Existing asset names (release-binaries.yml) are `<bin>-<ref_name>-<target>.<ext>`, i.e. `voxup-v0.6.0-x86_64-apple-darwin.tar.gz`, `.zip` on Windows. binstall's default templates will not match the `v{ version }` placement for `vox` (crate name `vox-cli`, asset prefix `vox`), so set them explicitly:

```toml
[package.metadata.binstall]
pkg-url = "{ repo }/releases/download/v{ version }/vox-v{ version }-{ target }.{ archive-format }"
bin-dir = "{ bin }{ binary-ext }"
pkg-fmt = "tgz"

[package.metadata.binstall.overrides.x86_64-pc-windows-msvc]
pkg-fmt = "zip"
```

(For voxup replace `vox-` with `voxup-`.) Verify archive layout: the voxup tarball has the binary at the archive root (matches `bin-dir`); check the `vox` archive. Add a CI smoke test per release: `cargo binstall --no-confirm --force voxup@<version>` on three OSes after the release is published (this is the "live install proof"). Metadata keys and template variables are from the binstall SUPPORT.md (HIGH). Skip minisign `signing` metadata: checksums + GitHub attestations suffice.

Constraint: a published prerelease or draft is invisible to binstall; only stable tags matter. Unpublished-draft assets 404, so the smoke test must run after the human Publish click.

---

## 5. Package-manager channels (Homebrew, Scoop, winget)

**Central rule: generate everything from one `release-manifest.json`** (version, per-asset URL, sha256, target triple, tier/backend), uploaded as a release asset by the publish job. Homebrew formula, Scoop manifest, winget manifest, binstall smoke test, voxup, and the docs download page all read it. Implement as a `vox ci release-manifest` subcommand (repo rule: glue is `.vox`/`vox ci`, not new `.sh`/`.py`).

### Homebrew tap

- New repo `vox-foundation/homebrew-vox` (the stub comment in release-installers already names it). Install: `brew install vox-foundation/vox/vox`.
- **Formula `vox.rb` (CLI):** prebuilt tarballs with `on_macos`/`on_linux` x `on_arm`/`on_intel` url+sha256 blocks, `test do assert_match version.to_s, shell_output("#{bin}/vox --version")`. Rendered from a template by the release job and committed to the tap. Not `mislav/bump-homebrew-formula-action` (v4.2): it bumps a single url/sha, which cannot express four platform blocks. Not `dawidd6/action-homebrew-bump-formula` (v11): oriented to homebrew-core's `brew bump-formula-pr`.
- **Cask `vox-axis.rb` (Tauri .dmg):** only after the dmg is Developer-ID signed + notarized. Homebrew deprecated unsigned casks in 5.0.0 and the official tap disables Gatekeeper-failing casks from 2026-09-01; third-party taps are not bound by that, but `--no-quarantine` was removed, so an unsigned cask is a broken UX anyway. Signing is therefore a prerequisite for the cask.
- Auth: fine-grained PAT (or GitHub App token) with `contents: write` on the tap repo only, stored as `HOMEBREW_TAP_TOKEN` (USER creates; secret absent today). The workflow pushes directly to the tap's `main`; tap CI runs `brew audit --strict --online` and `brew install --formula` on macOS + Linux (setup via `Homebrew/actions/setup-homebrew@main`).
- Trigger: `release: types: [released]`.

### Scoop bucket

- New repo `vox-foundation/scoop-vox` from the official bucket template. Its bundled `excavator.yml` (ScoopInstaller GitHub actions) runs on a schedule, reads `checkver: github` + `autoupdate` and commits version bumps itself, hashes taken from `checksums.txt` via `hash.url`. **Zero coupling to the release workflow**, lowest maintenance. Latency of up to an hour is acceptable.
- Manifest points at the Windows zip (portable `vox.exe`, `voxup.exe`, `bin` entries). Excavator ignores prereleases by default.
- Verify with a `windows-latest` job: `scoop bucket add vox ...; scoop install vox; vox --version`.

### winget

- Package identifier e.g. `VoxFoundation.Vox`; installer = signed `vox-cli-X.Y.Z-x86_64.msi` (InstallerType `wix`/`msi`).
- **First version is a one-time interactive USER step** (`komac new`, needs a classic PAT with `public_repo` and a fork of `microsoft/winget-pkgs`; Komac's own README says fine-grained tokens cannot open the PR). After the first PR is merged, CI runs `komac update VoxFoundation.Vox --version X.Y.Z --urls <msi-url> --submit` from a `release: released` job on any runner (Komac is cross-platform; v2.17.2). Secret `WINGET_TOKEN` (USER).
- Do NOT use `vedantmgoyal9/winget-releaser`: last tagged release v2 on 2025-01-27 and the README tells users to track `@main`; it is only a wrapper over Komac. Run Komac directly (download the pinned release binary, verify checksum).
- Verification differs from other channels: winget-pkgs PR validation and merge takes hours to days. Define "proven" for winget as "PR opened and winget-pkgs validation pipeline green", with the live `winget install` check performed when it merges (a scheduled follow-up check, not a release-blocking one).

---

## 6. ghcr.io multi-arch image

- **Do not recompile in Docker.** `COPY` the already-built, already-signed linux release tarball into a slim runtime image. Needs a `aarch64-unknown-linux-gnu` release leg (none today): use `ubuntu-24.04-arm` (4 vCPU, 16 GB, free for public repos) with the same `ubuntu:22.04` container for glibc 2.35. Since the Dockerfile has no `RUN` of foreign-arch code, **QEMU is not required** (skip `setup-qemu-action`).
- Dockerfile: `FROM debian:bookworm-slim` (glibc 2.36 >= 2.35 build floor), `ARG TARGETARCH`, `COPY dist/linux-${TARGETARCH}/vox /usr/local/bin/vox`, non-root user, `ENTRYPOINT ["vox"]`. Which binaries: `vox` only (+ `voxup`); the ML/GPU variants stay out of the image.
- Workflow: `docker/login-action@v4.8.0` (GHCR, `packages: write` on this job only) -> `docker/metadata-action@v6.2.0` (`type=semver,pattern={{version}}`; `latest` only for non-prerelease) -> `docker/setup-buildx-action@v4.4.1` -> `docker/build-push-action@v7.4.0` with `platforms: linux/amd64,linux/arm64`. Package visibility defaults to private on first push: USER flips it to public once (GitHub UI), otherwise anonymous `docker pull` fails.
- Proof: `docker run --rm ghcr.io/vox-foundation/vox:X.Y.Z --version` on both amd64 (hosted) and arm64 (`ubuntu-24.04-arm`) runners, anonymous (no login step).
- Optional: `actions/attest@v4.2.2` with `push-to-registry: true`.

---

## 7. Apple Developer ID signing, notarization, stapling

**Use native Xcode tools on macOS runners; do not use rcodesign.** `indygreg/apple-platform-rs` last release is apple-codesign 0.29.0 (2024-11-29), stale, and we need macOS runners for Tauri regardless.

Two signing surfaces:

1. **Tauri app (`vox-gui`):** already wired through `tauri-apps/tauri-action@v1` (action-v1.0.0) with `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID`. Change to App Store Connect **API-key notarization** (`APPLE_API_ISSUER`, `APPLE_API_KEY`, `APPLE_API_KEY_PATH` written from a secret): no app-specific password tied to a person, no 2FA surprises. Tauri notarizes and staples the .app; verify the .dmg too. Also sign the sidecars staged by `stage-tauri-sidecars` (`vox`, `vox-ml-cli`, ...): Tauri signs bundled externalBin sidecars, but verify with `codesign --verify --deep --strict` in the proof step.
2. **Bare CLI binaries and plugin dylibs (currently unsigned):** new reusable composite action `.github/actions/macos-sign-notarize` run in the macOS build legs before packaging:
   - `apple-actions/import-codesign-certs@v7.2.0` (Developer ID Application .p12 into a temp keychain)
   - `codesign --force --options runtime --timestamp --sign "$APPLE_SIGNING_IDENTITY" <bin>`
   - `ditto -c -k --keepParent` to a zip, `xcrun notarytool submit --key $P8 --key-id $ID --issuer $ISSUER --wait`
   - **Cannot staple bare Mach-O/zip/tar.gz** (stapling works only on app/dmg/pkg). Gatekeeper then verifies the ticket online; that is acceptable for CLI tools. Proof: `codesign --verify --strict`, `spctl -a -t exec -vv`, `xcrun stapler validate` (dmg/app only).
   - **Pitfall:** hardened-runtime `vox` loads plugin dylibs via dlopen. Library validation requires dylibs signed by the same Team ID, otherwise load fails only on signed builds (works unsigned in dev = classic "paper" bug). Sign every plugin dylib (`libvox_plugin_*.dylib`, metal, oratio) with the same identity, and add a post-sign smoke test that actually loads a plugin with the signed `vox`.

User-only prerequisites: Apple Developer Program enrollment (organization enrollment needs a D-U-N-S number, can take days to weeks; the Foundation is "in formation"), create a "Developer ID Application" certificate, export .p12 (base64), create an App Store Connect API key (Developer role). We do not need a "Developer ID Installer" cert (no .pkg).

Secrets to add: `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_TEAM_ID`, `APPLE_API_ISSUER`, `APPLE_API_KEY`, `APPLE_API_PRIVATE_KEY`. Scope them to a GitHub Environment `release-signing` restricted to tags, so PR/fork runs can never reach them.

---

## 8. Windows: Azure Artifact Signing (formerly Trusted Signing)

- Action: `Azure/artifact-signing-action@v2` (v2.0.0; identical release to the old `azure/trusted-signing-action`), Windows runners only (`windows-2025`/`windows-2022`, no Arm). Uses SignTool underneath; timestamp RFC3161 `http://timestamp.acs.microsoft.com`, digest SHA256 (files must be timestamped: the leaf certificate lives 3 days).
- Auth: **OIDC via `azure/login@v3.1.0`** (`permissions: id-token: write`, federated credential on the app registration for subject `repo:vox-foundation/vox:environment:release-signing`), not a client secret. Role needed: "Artifact Signing Certificate Profile Signer". Endpoint region must match the account (`https://eus|wus2|cus|weu....codesigning.azure.net/`); the existing hardcoded `cus` must be confirmed against the account the user creates.
- What to sign (today only the Tauri MSI is signed, post-hoc):
  - Tauri: set `bundle.windows.signCommand` to `artifact-signing-cli -e <endpoint> -a <acct> -c <profile> -d "Vox" %1` so the app exe and the installer are signed during bundling (documented in Tauri's Windows signing guide). Keep the action step only for non-Tauri artifacts.
  - `release-binaries.yml` Windows leg: sign `vox.exe`, `voxup.exe`, `vox-lsp.exe`, `vox-ml-cli.exe`, `vox-langtool.exe` and plugin `.dll`s BEFORE zip/MSI packaging (`files-folder`, filter `exe,dll`).
  - cargo-wix MSI: sign after build.
- **Hard-fail on stable tags:** the current "warn and ship unsigned MSI" step is paper-code for a public release. Stable tag + missing secrets = job failure; nightly may warn. Proof step: `signtool verify /pa /v` and `Get-AuthenticodeSignature` status `Valid` on downloaded assets.
- Prerequisites and risks (user-only, parallel with the user via the browser): paid Azure subscription (free/trial/sponsored NOT supported), register `Microsoft.CodeSigning`, create account + identity validation (role "Artifact Signing Identity Verifier"; portal only; cannot be expedited; three attempts) + certificate profile (Public Trust). **LOW-confidence risk:** organization validation historically required a verifiable organization history (a 2025 Q&A post says 3 years and US/Canada only; the current FAQ points to the quickstart prerequisites for eligible countries, which I could not read). A Foundation formed in 2026-09 may fail organization validation; the fallback is Individual validation (billing-account identity + Verified ID/Face Check) or a conventional OV certificate/HSM. Start validation immediately; do not let it sit on the critical path of the phase. No EV certificates are offered, so SmartScreen reputation builds from download history: the first releases will still show prompts.

---

## 9. CUDA, Linux glibc, and the Intel macOS timeout

### CUDA on hosted runners

- Build job: `runs-on: ubuntu-latest` + `container: nvidia/cuda:12.6.3-devel-ubuntu22.04` (12.9.1 and 13.0.2 `-devel-ubuntu22.04` tags also exist). Install in-container: `apt-get install -y build-essential curl git pkg-config libssl-dev`, then the existing `./.github/actions/setup-rust`. Keep `CUDA_COMPUTE_CAP: "80"` (hosted runner has no GPU or nvidia-smi); candle-kernels emits PTX, which a newer driver JIT-compiles forward (MEDIUM: confirm that candle 0.10.2/cudarc 0.17.8 build to PTX rather than SASS-only for the chosen cap). Locked versions: candle-core/kernels 0.10.2, cudarc 0.17.8.
- Requires only `contents: read`; note `actions/checkout@v7` runs inside the container (needs `git` installed first, or use the `-devel` image plus a pre-step).
- The CPU plugin (`mens-candle-cpu`) goes in the same container for the glibc floor.
- Keep `continue-on-error: true` ONLY for nightly; on stable tags a missing CUDA zip must fail the publish job, otherwise `voxup --ml cuda` has nothing to fetch ("no paper code"). End-to-end GPU test remains the user's NVIDIA machine (decision 3); record the driver minimum (CUDA 12.6 -> driver >= 560.x, MEDIUM).

### Linux glibc floor

Build every Linux artifact (`vox*`, voxup, plugins, deb inputs) in `container: ubuntu:22.04`. A smoke job should `ldd --version`/`objdump -T | grep GLIBC_ | sort -V | tail -1` and assert <= 2.35. This also makes future `ubuntu-latest` bumps irrelevant.

### Intel macOS x86_64 and macOS build time

Measured (run 47246199184): aarch64-apple-darwin 01:47 -> 04:42 (success at 2h55m, near the 180-min cap), x86_64 cross-compile cancelled at the cap, Windows 2h43m, Linux 1h20m. Priority order of fixes:

1. **De-duplicate compiles.** `release-binaries`, `release-installers` (`publish-macos-brew`, `build-linux-deb`, `build-windows-msi`) and `release-gui` each rebuild `vox` from scratch with `--profile dist` (fat LTO, codegen-units=1). Build once per target, upload, and have packagers download. Single orchestrator `release.yml` using `workflow_call` for the sub-workflows is the cleanest way to share `needs:` and the version/build-number job.
2. **Shard `ci release-build --package all`** into core vs plugins; the metal plugins already have their own jobs (`gpu-plugin-metal`), so `--package all` on the core leg is likely rebuilding them. Measure with `--timings` before cutting.
3. **Warm the cache from a scheduled run on `main`.** `Swatinem/rust-cache@v2.9.3` saves only on `main` (repo rule). `nightly-artifacts.yml` runs on schedule against the default branch, so it can save `--profile dist` caches that tag runs restore (tags can read default-branch caches). Risk: the 10 GB Actions cache budget with LRU; per-target dist caches are large. Measure size before committing; prune `target/dist` of workspace crates.
4. **Native Intel runner for x86_64:** `macos-15-intel` (4 vCPU, 14 GB; other macOS images are 3-core M1 / 7 GB). Note GitHub's Intel runner end date is not stated on the runner page; third-party sources say Aug 2027 (last Intel image). `macos-13` is retired (closed 2025-12-04). Treat `x86_64-apple-darwin` as best-effort/tier-2 with a documented sunset (also ship a Rosetta note); do not build a plan that needs Intel macOS beyond 2027.
5. Last resort: ship the universal binary path via `lipo` from the arm64 leg plus a separate x86_64 leg with thin LTO. Do not raise the 180-min cap (non-negotiable).

---

## 10. Nightly channel as a distribution channel (scope items 12-13)

- **Tag/release naming:** keep `nightly-YYYYMMDD` (cannot match the narrowed `v...` globs). Release is `--prerelease --latest=false`, NOT draft, title `Vox nightly YYYY-MM-DD (0.7.0-nightly.YYYYMMDD+build.N)`. Assets include `release-manifest.json`, `checksums.txt`, installers named with the full version.
- **Published by GITHUB_TOKEN so it will not trigger `release:` workflows** (bundle-release, docs deploy, tap updates): desirable, since none of those should run for nightlies. Nightly docs refresh is an explicit `workflow_dispatch` or the daily docs cron.
- **Retention:** add a `prune-nightlies` job at the end of `nightly-artifacts.yml` (`contents: write`): `gh release list --limit 200 --json tagName,createdAt,isPrerelease`, filter `^nightly-[0-9]{8}$`, keep the newest 14 plus the first nightly of each of the last 3 months, `gh release delete "$tag" --cleanup-tag --yes` for the rest. No third-party action. Workflow artifacts already use `retention-days: 7`.
- **voxup channels** (`--channel stable|nightly|<version>`): stable = highest `semver` among non-draft, non-prerelease `v*` releases (NOT max `published_at`; fix `fetch_latest`); nightly = newest `nightly-*` prerelease; exact = `fetch_by_tag` (already exists). `voxup update` must stay within the installed channel and never downgrade a stable install to a nightly. Add tests: stable resolution with a newer published nightly present.
- **Dev provenance:** `vox --version` prints version, build number and git hash; `vox doctor` prints channel; add `vox version --json` for docs/plugin compat checks.

---

## 11. Docs: auto-deploy voxlang.org on release (scope item 7)

Existing: `docs-deploy.yml` (build-docs, deploy-pages, `deploy-cloudflare` via `pnpm exec wrangler pages deploy dist --project-name=vox-docs`, smoke-test; wrangler pinned 4.146.0, latest 4.173.1, optional bump). Reuse it.

- Add `workflow_call` and `workflow_dispatch` inputs (`release_tag`) to `docs-deploy.yml`; the release orchestrator's last job runs `gh workflow run docs-deploy.yml -f release_tag=vX.Y.Z` (`actions: write`). `workflow_dispatch` is the one event type GITHUB_TOKEN may trigger. Alternatively `on: release: types: [released]` directly (works because a human published). Do both: release trigger for the happy path, dispatch for reruns.
- Build step: `docs-astro/scripts/setup-content.mjs` (already prebuild) gains a step that downloads `release-manifest.json` for `release_tag` (or latest stable) into `docs-astro/src/generated/release.json`. Download page, install snippets, version badge, release-notes post (generated from git-cliff output for the tag) all import that JSON at build time; no version strings are hardcoded. The /download page also fetches the Releases API client-side as a freshness fallback for older versions (unauthenticated 60 req/h/IP is fine for a page load; cache in localStorage).
- Sibling repo `../voxlang.org`: if its own Cloudflare Pages project is the deploy target, triggering it from `vox-foundation/vox` needs a cross-repo token (`repository_dispatch` with a PAT/GitHub App token; GITHUB_TOKEN cannot cross repos). USER secret decision; prefer a single deploy path from this repo (one project `vox-docs`) to avoid it. `vox ci cross-repo-parity` already gates parity.
- Existing secrets `CF_*` suffice for Pages. Do NOT switch to `cloudflare/wrangler-action` (v4.1.3); the repo's pinned wrangler works.

## 12. Versioned docs and the drift gate (scope item 8)

**Versioning recommendation (phased):**
- **v0.6.0 ship:** per-page `since` / `until` optional frontmatter fields (extend the content collection schema; `vox-doc-pipeline` lint validates them), a `<VersionBadge>` component, and a site-wide banner component that compares the page's version scope to the viewed channel ("This page describes v0.6; latest is v0.7"). Zero snapshots, zero extra build time, works with the existing generated-content pipeline, starlight-links-validator, starlight-llms-txt and Pagefind.
- **When v0.7 branches and breaking doc divergence appears:** immutable per-release snapshots. Choose then between (a) `starlight-versions` 0.10.2 (verified active; requires `docsVersionsLoader()` second collection; copies every page into `src/content/versions/<slug>/`: 933 pages x N versions in git, and it must be reconciled with `setup-content.mjs` which generates `docs-astro` content from `docs/src`), or (b) deploying the tagged build as a separate Cloudflare Pages deployment (`wrangler pages deploy dist --project-name vox-docs-0-6`) behind a version switcher. (b) keeps the repo small but needs a Pages project per version. Decide at v0.7 with real data.
- Do not adopt `starlight-versions` now: its value is snapshots, which v0.6.0 (first release) does not need, and the cost scales with the 933-page tree.

**Drift gate (new, reuse existing pieces):**
- Existing: `vox ci command-sync` regenerates `docs/src/reference/cli-command-surface.generated.md` etc.; `vox ci ssot-drift`; `docs-drift-refresh.yml`; `vox-doc-pipeline` (frontmatter + vox doctests).
- Add `vox ci docs-vs-release`: install the latest stable `vox` via `voxup` in a clean runner (this doubles as the live-install proof), run `vox --help`/`vox <cmd> --help` recursively to emit the real command+flag set, and fail if any doc code fence (` ```bash`/`sh` with `vox ...`) or inline command references a command/flag absent from that binary, unless the page's `since:` is newer than the installed version (documents unreleased features) or `until:` is older. Also fail on hardcoded version strings in docs outside generated files (regex `0\.\d+\.\d+` allowlist = the manifest-derived tokens). Runs on PRs touching `docs/**` (fast: no build) and nightly against `main` + latest stable.
- Today's open nightly failure #747 (Docs Drift Refresh) must be green first (roadmap Phase 650).

---

## 13. Integration order and user-only blockers

| Action | Owner | Blocks |
|--------|-------|--------|
| Narrow tag triggers, move GSD tags to `milestone-vX.Y`, tag-protection ruleset for `v*` | agent (ruleset: USER or admin) | Everything |
| Apple Developer enrollment, Developer ID cert (.p12), App Store Connect API key | USER (browser, parallel) | macOS signing, Homebrew cask |
| Azure subscription, Artifact Signing account, identity validation, cert profile, OIDC app registration | USER (browser, parallel) | Windows signing, winget MSI trust |
| crates.io token (`publish-new`) then trusted-publisher setup x9 | USER | crates.io channel |
| `HOMEBREW_TAP_TOKEN`, create repos `homebrew-vox`, `scoop-vox` | USER | brew/scoop |
| `WINGET_TOKEN` (classic PAT `public_repo`), fork `microsoft/winget-pkgs`, first `komac new` | USER | winget |
| Make `ghcr.io/vox-foundation/vox` package public after first push | USER (one click) | container proof |
| GitHub Environments `release-signing`, `crates-io` with required reviewers | USER/admin | signing, publish |
| Delete old draft releases (v9.8, v9.0, v7.6, v7.5, nightly-20261126) | USER | clean slate |

Suggested build order: (1) tag namespace + version scheme + build-number job; (2) glibc/CUDA containers + de-duplicated sharded builds so a full tag run completes in budget; (3) unsigned dry-run release as a prerelease `v0.6.0-rc.1` through the real pipeline; (4) signing layered in as accounts become ready; (5) channels (crates, brew, scoop, winget, ghcr) with per-channel live-install proof; (6) docs auto-deploy + drift gate; (7) cut `v0.6.0`.

---

## 14. Alternatives considered

| Category | Recommended | Alternative | Why not |
|----------|-------------|-------------|---------|
| Release orchestration | Keep release-prepare + git-cliff + `ssot_probe` | release-plz (action v0.5.149) / cargo-release | Per-crate bumps, would fight lockstep workspace and git-cliff; 135 of 144 crates unpublishable |
| Release orchestration | Existing workflows, consolidated | cargo-dist 0.34.0 | Takes over workflow generation; cannot express plugin zips, Tauri, voxup tiers, drafts-then-click |
| Crates auth | OIDC trusted publishing after bootstrap token | Long-lived `CARGO_REGISTRY_TOKEN` | Leak risk; enforce-mode available only for trusted publishing |
| Apple signing | Native codesign/notarytool | rcodesign (0.29.0, 2024-11) | Stale; macOS runners needed anyway |
| Windows signing | Artifact Signing + OIDC | Self-managed OV cert on HSM / secrets-based SP | Cost, key custody; SP secret is leak-prone |
| winget | Komac v2.17.2 direct | winget-releaser v2 | Wrapper, last tag 2025-01-27 |
| Homebrew | Templated formula pushed to own tap | mislav/bump-homebrew-formula-action v4.2; homebrew-core | Single-URL bump only; core needs notability and source builds |
| Scoop | Bucket-native Excavator | Push manifest from release workflow | Extra coupling and token for no gain |
| CUDA | nvidia/cuda container | Jimver/cuda-toolkit v0.2.36 | Depends on NVIDIA apt repo existing for runner OS; broke on 26.04 |
| Intel mac | Shard + dedupe, then `macos-15-intel` | `macos-13` | Retired 2025-12-04 |
| Docker arch | Native arm64 artifact + COPY | QEMU emulated build | Slow, unnecessary |
| Docs versions | since/until + banner now; snapshots later | starlight-versions now | Folder-copy of 933 pages; no need for a first release |

## 15. What NOT to add

cargo-dist, release-plz, cargo-release, rcodesign, winget-releaser, `trusted-signing-cli`, Jimver CUDA action, `macos-13`, Chocolatey/Snap/Flatpak/AUR/.pkg installers (out of decisions), Homebrew-core submission, Tauri auto-updater (separate signing key system; not requested), QEMU, GoReleaser, publishing any prerelease to crates.io, a second docs-deploy path, a `vox-cli` full-graph crates.io publish (deferred by decision 2).

## Installation (tooling, not product deps)

```bash
# Local verification helpers (CI uses the actions above)
cargo install --locked artifact-signing-cli        # Tauri signCommand on Windows runners
cargo binstall komac@2.17.2                         # winget manifest PRs (pin release binary in CI)
npm view starlight-versions version                 # 0.10.2 (reference only; not installed)

# Proof commands, per channel
cargo binstall --no-confirm voxup@0.6.0
brew install vox-foundation/vox/vox
scoop bucket add vox https://github.com/vox-foundation/scoop-vox && scoop install vox
docker run --rm ghcr.io/vox-foundation/vox:0.6.0 --version
codesign --verify --strict --deep vox && spctl -a -t exec -vv vox && xcrun stapler validate Vox.dmg
signtool verify /pa /v vox.exe
```

## Sources

- crates.io trusted publishing: Rust blog 2025-07-11 and 2026-01-21 crates.io updates; Rust Forge trusted-publishing page; `rust-lang/crates-io-auth-action` releases (v1.0.6) (HIGH/MEDIUM)
- Azure Artifact Signing: github.com/Azure/artifact-signing-action README (v2, OIDC example, Windows-only); learn.microsoft.com/azure/artifact-signing/faq (updated 2026-11-20); Tauri Windows signing guide (artifact-signing-cli, signCommand) (HIGH)
- Tauri config reference (WixConfig version fields 3/4 max 65535) (HIGH); prerelease-to-MSI rejection rule (MEDIUM, from memory)
- GitHub: runner reference docs (macos-15-intel 4 vCPU/14 GB, ubuntu-24.04-arm), changelog 2026-09-17 "Ubuntu 26 generally available and latest migration", changelog 2025-09-19 macOS 13 closing (HIGH); macos-15-intel end date Aug 2027 (MEDIUM, third-party)
- Homebrew 5.0.0 / 6.0.0 release notes (unsigned cask deprecation, 2026-09 disable in official tap) (HIGH)
- cargo-binstall SUPPORT.md/README (metadata keys, templates) (HIGH)
- Komac README (update/--submit/token requirements) (HIGH)
- HiDeoo/starlight-versions: npm registry (0.10.2, 2026-10-30; peer starlight >=0.39) (HIGH)
- Repo evidence: run 47246199184 job timings and CUDA log, `release-*.yml`, `voxup/src/channel.rs`, `vox-build-meta/src/lib.rs`, `cargo tree -p voxup`, `profiles.v1.yaml` (HIGH)
- Action versions: `gh api repos/<owner>/<repo>/releases/latest` on 2026-12-11 (HIGH)
