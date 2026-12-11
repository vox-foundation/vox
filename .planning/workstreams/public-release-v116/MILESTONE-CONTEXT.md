# Milestone v11.6 context — First Public Release (Vox v0.6.0)

Gathered 2026-12-11 from a survey of the repo plus user decisions. Consumed by researchers and roadmapper.

## Survey facts (verified 2026-12-11)

- Release workflows exist: `release-prepare.yml` (workflow_dispatch, git-cliff bump), `release-binaries.yml`, `release-installers.yml`, `release-gui.yml` (all `on: push: tags: v*`), `bundle-release.yml` (on release published), `nightly-artifacts.yml` (draft prerelease), `version-tag-guard.yml`, `distribution-parity.yml`. `cliff.toml`, `scripts/install.sh`, `scripts/install.ps1`, `crates/voxup` (with `profiles.v1.yaml` distribution SSOT) exist.
- **No release was ever published.** GitHub has only drafts: v9.8, nightly-20261126, v9.0, v7.6, v7.5. Root cause: GSD planning milestone tags (`vX.Y`, e.g. v7.5, v9.8) match the `v*` release trigger. version-tag-guard even special-cases 2-component tags as "GSD milestone tags".
- Last release-binaries run (v9.8, run 47246199184): all builds succeeded except `Build x86_64-apple-darwin` (cancelled after ~3h, 180-min cap) and `Build mens-candle-cuda plugin` (failure); `Publish GitHub release` skipped. Workflows force `draft: true`.
- Draft v9.8 assets: `checksum.txt`, `vox-cli-0.6.0-x86_64.msi`, `vox-cli_0.6.0-1_amd64.deb`, `vox-darwin.tar.gz`.
- Workspace version: `0.6.0` (`Cargo.toml [workspace.package]`). 144 crates.
- voxup tiers (`crates/voxup/profiles.v1.yaml`): `minimal` (vox-langtool, bundle vox-base, no desktop), `default` (vox + vox-lsp + Axis desktop, bundle vox-fullstack), `full` (vox, vox-lsp, vox-ml-cli, voxup + desktop, bundle vox-dev). Binaries: vox, vox-langtool, vox-ml-cli, vox-lsp, voxup, vox-gui.
- Plugin bundles (`crates/vox-plugin-catalog/catalog.toml`): vox-base, vox-fullstack, vox-ml, vox-ml-metal, vox-mesh, vox-server, vox-edge, vox-dev, vox-mobile. GPU plugins: `vox-plugin-mens-candle-{core,cuda,metal}` (dylib + Plugin.toml zip assets), `vox-plugin-nvml-probe`, speech (oratio) plugin.
- `profiles.v1.yaml` `publish.enabled: false`; publish set starts vox-crypto, vox-plugin-types, vox-plugin-api, vox-plugin-sdk, voxup, vox-ast...
- voxup's internal deps: vox-bounded-fs, vox-crypto, vox-mesh-types, vox-scaling-policy, vox-secrets (6-crate closure incl. voxup).
- crates.io: `vox` is owned by fasterthanlime (bearcove/vox, 0.10.0-rc.7) — unavailable. `vox-cli`, `voxup`, `vox-crypto`, `vox-plugin-sdk` names are free.
- Repo `vox-foundation/vox` is public. Repo secrets present: CF_*, COOLIFY_*, OPENROUTER_API_KEY, SSOT_AUTOREGEN_TOKEN, CI_HEALTH_PUSH_URL. **Missing:** CARGO_REGISTRY_TOKEN, Apple signing/notarization, Windows signing, Homebrew/Scoop/winget tokens.
- Self-hosted CI fleet retired; all CI is GitHub-hosted, 30-min PR job cap, 180-min slow-lane cap (enforced by workflow-policy-guard).
- `vox-cli` default features: keyring-store, script-execution, gui. Release builds add `heavy-retrieval`.
- voxlang.org = Astro/Starlight in `docs-astro/` (deployed to Cloudflare Pages; sibling repo `../voxlang.org`).

## User decisions (2026-12-11)

1. First public version: **v0.6.0**. GSD milestone tags move to a separate namespace (e.g. `milestone-vX.Y`) so they never trigger release workflows; release triggers narrow to `vX.Y.Z[-pre]`.
2. Cargo: publish the **voxup closure + plugin SDK crates** to crates.io. `cargo install voxup` -> `voxup install --tier ... --ml ...` fetches prebuilt binaries. `cargo binstall` / `cargo install --git` for the CLI. Full-graph `vox-cli` crates.io publish is deferred.
3. CUDA: **build on hosted runners** (CUDA toolkit, no GPU needed to compile); end-to-end CUDA smoke test is run on a user-provided NVIDIA machine.
4. Channels beyond GitHub Releases / install.sh+ps1 / voxup / crates.io: **Homebrew tap, Scoop + winget, ghcr.io container image**.
5. Signing: **sign both** — Apple Developer ID + notarization; Windows via Azure Trusted Signing (user provisions accounts/secrets).
6. Variant/version picker: **voxlang.org /download** page reading the GitHub Releases API (OS x tier x ML backend none/CPU/Metal/CUDA, older versions selectable).

## Non-negotiables

- "No paper code": every channel is proven by a live install from the published artifact, not by a workflow that merely exists.
- Release objects must not be published from GSD tags; publishing is deliberate.
- Existing workflow caps (30/180 min) are not raised; slow jobs are cached, sharded, or moved.
- User-only actions (account creation, tokens, cert enrollment, deleting old drafts, publishing) are isolated so unblocked work proceeds first.

## Added scope (user, 2026-12-11, mid-questioning)

7. **voxlang.org updates automatically on every release**: publishing a release triggers the docs/site deploy (download page, release notes/news post, install commands, version badges) with no manual step.
8. **Version-relevant docs and drift handling**: docs know which Vox version they describe (versioned docs or per-page `since`/`until` version tags, a version switcher or "latest vs older" banner), install snippets are generated from the release manifest (never hardcoded versions), and a CI drift gate fails when docs reference commands/flags/versions that the released binary does not have.
9. **Signing accounts registered now**: Apple Developer Program enrollment and Azure Trusted Signing (Artifact Signing) account + identity validation, done with the user in parallel via the browser; signing is then confirmed on real artifacts (`codesign --verify`, `spctl -a`, `xcrun stapler validate`; `signtool verify /pa` / Get-AuthenticodeSignature).

## Added scope (user, 2026-12-11, second message) — versioning, build numbers, nightlies, dev versions

10. **Fix the failing nightly CI/CD first, in parallel** (open `nightly-failure` issues 2026-12-11: #750 Nightly Artifacts, #747 Docs Drift Refresh, #737 Harness Eval (Nightly Live), #732 Differential gate, #731 GUI Cross-Platform Build, #585 Mutation (vox-compiler), #583 Nightly). A green nightly is the precondition for any release phase. Being fixed now in a parallel session; roadmap Phase 650 = verify all nightlies green and close the issues.
11. **Versioning system review & enhancement.** Today: `Cargo.toml` workspace version has been `0.6.0` across thousands of commits; `crates/vox-build-meta` injects `VOX_BUILD_NUMBER` (= `git rev-list --count HEAD`, `VOX_BUILD_NUMBER` env override for shallow/packager builds) → `0.6.0+build.N (GITHASH)`. Nightly artifacts use ref `nightly-YYYYMMDD` and `ci release-build --version nightly-YYYYMMDD`, as draft prereleases. Needed: a defined dev-version scheme so dev/nightly builds are distinguishable from and ordered before releases (e.g. after v0.6.0 the workspace moves to `0.7.0-dev`; nightlies = `0.7.0-nightly.YYYYMMDD+build.N`), monotonic build numbers that survive shallow CI clones, one source for version strings across CLI `--version`, plugins (Plugin.toml version equality check), Tauri bundle version (MSI forbids semver prerelease — needs mapping), voxup manifest, docs, and crates.io (prerelease semantics).
12. **Nightly channel as a real distribution channel**: `voxup install --channel nightly|stable|<version>`, nightlies published (prerelease, not draft) with retention/pruning, distinct from GSD milestone tags and from stable releases.
13. **Development versions of Vox**: users/contributors can tell exactly which commit a binary came from, install a specific dev build, and docs/plugins/compat checks treat dev builds correctly.

## Decision update (user, 2026-12-11) — first public version is v0.7.0

Remote tags `v0.6.0` (annotated → `b81ef6991`, 2026-05-26), `v0.6.0-rc.4748`, `v0.0.0-test` already exist on origin; no release was published from them. Decision: **leave them untouched; first public release is v0.7.0** (workspace bumped 0.6.0 → 0.7.0 at release). After release, development moves to `0.8.0-dev`; nightlies `0.8.0-nightly.YYYYMMDD+build.N`. Supersedes "v0.6.0" in decision 1. version-tag-guard must also require the tagged commit to be on `main`.
All 9 planned crate names (voxup closure + vox-plugin-types/api/sdk, vox-ast) are free on crates.io (checked 2026-12-11).
