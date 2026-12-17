# Architecture Patterns

**Domain:** Release engineering and multi-channel distribution of a Rust toolchain (Vox v0.6.0, milestone v11.6)
**Researched:** 2026-12-11
**Scope:** only what the NEW capabilities need. Read from the repo: `.github/workflows/{release-prepare,release-binaries,release-installers,release-gui,bundle-release,nightly-artifacts,version-tag-guard,distribution-parity,docs-deploy}.yml`, `crates/voxup/src/*`, `crates/voxup/profiles.v1.yaml`, `crates/vox-build-meta`, `crates/vox-cli/src/commands/ci/{release_build,docs_cli_claims}.rs`, `crates/vox-plugin-catalog/catalog.toml`, `crates/_public.toml`, `scripts/install.{sh,ps1}`, `packaging/`, `docs/src/reference/installation.md`.
**Overall confidence:** MEDIUM-HIGH. Workflow graph and code facts are HIGH (read directly). GitHub platform behaviours (GITHUB_TOKEN event suppression, tag-glob syntax, immutable releases, macOS runner Metal access, crates.io trusted publishing) are MEDIUM and flagged where they matter.

---

## 1. Current state (verified)

### 1.1 Workflow graph today

```
push tag v*  ──┬─> version-tag-guard   (exits 0 for 2-component tags = GSD milestones)
               ├─> release-binaries    build[4 targets x 5 serial fat-LTO links] ─┐
               │                       gpu-plugin-metal (x2) ─ continue-on-error  ├─> publish (DRAFT)
               │                       gpu-plugin-cuda (cuda,cpu) ─ c-o-e          │   checksums.txt + SBOM
               │                       oratio-plugin (x3) ─ c-o-e                  │   (c-o-e)
               │                       dist-verify (rebuilds vox, fat LTO)  ───────┘
               ├─> release-installers  voxup smoke, MSI (rebuild vox), DEB (rebuild vox),
               │                       brew tarball (rebuild vox) ─> publish (DRAFT, appends)
               │                       E2E steps only on workflow_dispatch (draft = nothing to download)
               └─> release-gui         Tauri x3 (rebuilds sidecars) ─> publish (DRAFT "Vox Desktop App <tag>")

release: published ──> bundle-release  7 bundles x 2 targets = 14 jobs, EACH rebuilds vox-cli fat LTO
                                       attaches with draft:true,prerelease:true

cron 07:00 ─> nightly-artifacts  copy of the above (build, gui, plugin zips) ─> `gh release create --draft --prerelease nightly-YYYYMMDD`
workflow_dispatch ─> release-prepare   git-cliff bump -> PR (no CI on that PR: GITHUB_TOKEN)
push main / PR   ─> distribution-parity (cargo test -p voxup --test distribution_parity)
push main        ─> docs-deploy  build-docs(30m) -> GitHub Pages + Cloudflare Pages(vox-docs) -> smoke
```

### 1.2 Why every release object is a draft

Three stacked reasons, only the first still holds:

1. `v*` matches GSD milestone tags (`v7.5`, `v9.8`, and `v11.6` when this milestone closes), so a tag push that was never a release builds and stages one. `draft: true` was the safety valve. The comments cite an "AGENTS.md release-safety rule"; I could not find that text in AGENTS.md, so the reference is dangling.
2. A draft cannot fire `release: published`, so `bundle-release` never ran (stated in `nightly-artifacts.yml` header: `release-installers` 0/5, `bundle-release` never ran).
3. Nobody ever published, so the drafts rotted. Draft-first is still the right *staging* state; it was never paired with a deliberate promote step.

### 1.3 What breaks today (ranked by blast radius)

| # | Break | Evidence | Consequence |
|---|-------|----------|-------------|
| B1 | Tag namespace collision | `tags: "v*"` in 4 workflows; `version-tag-guard` special-cases `^\d+\.\d+$` | Closing milestone v11.6 pushes tag `v11.6` and fires the whole release fan-out again |
| B2 | `build` job exceeds the 180-min cap on macOS | Five serial `--profile dist` fat-LTO links per target in one job; x86_64-apple-darwin cancelled at ~3 h; `publish` needs `build` so it was skipped | No release ever completes |
| B3 | vox-cli fat-LTO is rebuilt 6+ times per target | release-binaries `build` + `dist-verify`; release-installers MSI, DEB, brew; release-gui sidecars; bundle-release x14 | Wasted hours, and each rebuild is a separate chance to ship a different binary than the one tested |
| B4 | **voxup cannot install the `default` or `minimal` tier from this release layout** (by code reading; prove on the first RC) | `release_build.rs` packages one binary per archive (`vox-<tag>-<t>`, `vox-lsp-<tag>-<t>`, `vox-langtool-<tag>-<t>`); `voxup install.rs` downloads only `vox-<tag>-<t>` and `place_tier_binaries` bails if `vox-lsp` / `vox-langtool` are not inside it | Tier install fails after a "successful" release. Nothing tests this because the E2E steps are manual opt-in |
| B5 | `bundle-release` trigger is unreachable from automation and would un-publish | `on: release: published` fires only for human/PAT publishes (GITHUB_TOKEN events do not trigger workflows); its attach step uses `draft: true` on an already-published release | Bundles never attached; if triggered it risks flipping the release back to draft (MEDIUM: softprops update semantics) |
| B6 | Asset-name drift | draft v9.8 holds `checksum.txt`, voxup requires `checksums.txt`; brew job writes a second `checksum.txt` | Installer fails closed on a name typo |
| B7 | `voxup` and `install.sh` resolve "latest" with `releases?per_page=1` / newest published including prereleases | `channel.rs fetch_latest`, `install.sh` line 20 | Once nightlies are published prereleases, `voxup install` would pick a nightly |
| B8 | ML backend is not a voxup concept | `main.rs` has no `--ml`; `profiles.v1.yaml` tier->bundle only; plugin zips installed later by `vox plugin install` from the host's own version | Decision 6 (OS x tier x ML) has no client |
| B9 | CUDA plugin job failing, and Windows CUDA artifact has no job | `Plugin.toml` declares `windows-x86_64`; workflow builds only Linux | Declared artifact that can never exist |
| B10 | crates.io set not closed | `profiles.v1.yaml publish.crates` omits `vox-bounded-fs`, `vox-mesh-types`, `vox-scaling-policy`, `vox-secrets`, which `_public.toml` lists and voxup depends on | `cargo publish -p voxup` fails on unpublished deps; also `publish.enabled: false` |
| B11 | Tag-vs-Cargo guard compares only the stripped core | `version-tag-guard.yml` strips `-pre`/`+build` | Cannot tell `0.6.0-rc.1` from `0.6.0`; cannot enforce a dev/nightly scheme |
| B12 | `release-prepare` PR gets no CI and is the only version-bump path | Header comment | Bump cannot be trusted without manual review; needs App token |
| B13 | docs deploy is main-push only | `docs-deploy.yml` triggers; no `release`/`workflow_call`/release-tag input | A release does not update voxlang.org |
| B14 | Drift gate checks docs against HEAD source, not a shipped binary | `docs_cli_claims::cli_surface(root)` uses `clap::CommandFactory` of the current tree | Docs can describe flags the published binary lacks |
| B15 | Duplicated build logic | `nightly-artifacts.yml` re-implements release build/GUI/plugin steps | Nightly proves a copy of the pipeline, not the pipeline |
| B16 | No cache seed for `--profile dist` | `cache-seed.yml` has no dist reference | Every release build restores a cold dependency graph |

---

## 2. Recommended architecture

### 2.1 Tag namespaces (three, disjoint)

| Namespace | Pattern | Created by | Triggers |
|-----------|---------|-----------|----------|
| Release | `vX.Y.Z` and `vX.Y.Z-rc.N` | human after release PR merges (or `release.yml` dispatch with `ref`) | `release.yml` only |
| Nightly | `nightly-YYYYMMDD` (rerun: `nightly-YYYYMMDD.2`) | `nightly.yml` via `gh release create --target <sha>` | nothing (GITHUB_TOKEN-created; also does not match release glob) |
| GSD milestone | `milestone-vX.Y` | GSD tooling | nothing |

- Trigger glob (GitHub filter syntax, `.` is literal, `+` repeats the preceding class): `v[0-9]+.[0-9]+.[0-9]+*`. Matches `v0.6.0`, `v0.6.0-rc.1`; does not match `v11.6`. A first job re-validates with a strict regex (`^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(-rc\.[0-9]+)?$`) and fails otherwise; the glob is a prefilter, the regex is the gate.
- Existing GSD tags (`v7.5`, `v9.8`, ...) are not renamed or deleted (user-only, and harmless once the glob changes).
- **Dependency outside this repo:** the GSD tooling that creates `vX.Y` milestone tags must be reconfigured to `milestone-vX.Y` before v11.6 closes. Land the trigger narrowing first so even a stray `v11.6` is inert.
- `version-tag-guard.yml` becomes an exact comparison (see 2.7) and its 2-component special case is deleted.

### 2.2 One orchestrated pipeline

New `.github/workflows/release.yml` (orchestrator) with `workflow_call` reusables. Existing workflows are kept by name and converted, which keeps the many contract tests that look them up by filename close to valid.

```
release.yml  (on: push tags [release glob]; workflow_dispatch{tag, dry_run, skip_sign})
  plan                       ubuntu, 5m, fetch-depth 0: `vox ci release-plan` -> tag, channel, core_version,
                             display_version, build_number, commit, msi_version, docs_version  (outputs)
  ├─ build-cli      (reusable: release-binaries.yml)  matrix target(4) x package(5) = 20 jobs, each ONE fat-LTO link
  ├─ build-plugins  (reusable, same file)             metal x2, cuda(+cpu) linux, oratio x3, nvml-probe
  │       ▲ everything below consumes the SAME artifacts; nothing rebuilds vox-cli
  ├─ sign-macos     macos-latest, ≤45m   codesign + notarytool on CLI binaries, dylibs, then re-tar
  ├─ sign-windows   windows-latest ≤30m  Azure signing action over .exe/.dll, re-zip
  ├─ package        (reusable: release-installers.yml, bundle-release.yml)
  │                   MSI (`cargo wix --no-build`, binary placed at target/dist), DEB (`cargo deb --no-build`),
  │                   7 bundles from the downloaded vox + plugin zips (no cargo build), Homebrew tarball = the vox archive
  ├─ build-gui      (reusable: release-gui.yml)  sidecars staged from build-cli artifacts, not rebuilt;
  │                   Tauri signs .app (APPLE_*), azure step signs MSI
  ├─ dist-verify    ubuntu: run dist_binary_e2e against the downloaded signed-or-unsigned linux binary
  ├─ manifest       `vox ci release-manifest` over the ASSEMBLED, SIGNED files -> release-manifest.json,
  │                   checksums.txt (derived from manifest), SBOM (REQUIRED, no continue-on-error)
  ├─ attest         id-token+attestations: write; attest-build-provenance over all assets + attest-sbom
  ├─ stage-draft    `gh release create --draft` (never prerelease=false yet); upload all assets
  ├─ smoke-draft    reusable release-smoke.yml{source: draft}  voxup-only, local files (see 2.6)
  ├─ approve        job with `environment: release-publish` (required reviewer = the deliberate act)
  ├─ publish-hidden `gh release edit --draft=false --prerelease` (public, NOT latest)
  ├─ smoke-public   reusable release-smoke.yml{source: public}  every channel that exists without fan-out
  ├─ drift-released docs drift gate against the PUBLISHED binary (see 2.8)
  ├─ promote        `gh release edit --prerelease=false --latest`   (only if smoke-public + drift-released green)
  └─ fan-out (all `needs: promote`, independent, each idempotent, none blocks another)
        crates-io | homebrew | scoop | winget | ghcr | docs-deploy | news
        then smoke-channels (reusable release-smoke.yml{source: channel}) for brew/scoop/ghcr/cargo
```

Why publish-hidden then promote: a public prerelease is reachable by exact tag URL (so the clean-runner smokes use real public URLs, the "no paper code" proof) but invisible to `/releases/latest`, install.sh and the website. If the public smoke fails, nothing user-facing has changed; the fix is a new tag. `release: published` fires on the hidden publish (if a PAT/App token or a human publishes) and on nothing else relevant, so docs and channel fan-out are triggered explicitly by `promote`, not by the event.

**On `release: published` (scope item 7):** a release published by `GITHUB_TOKEN` does not trigger other workflows, only `workflow_dispatch` / `repository_dispatch` are exempt (MEDIUM, documented GitHub behaviour). So:
- `docs-deploy.yml` gains `on: release: types: [published]` (covers a human clicking Publish, or an App token) AND `workflow_dispatch: inputs.release_tag`.
- The orchestrator's `docs-deploy` fan-out job calls `gh workflow run docs-deploy.yml --ref main -f release_tag=vX.Y.Z` explicitly. Both paths share one concurrency group; duplicates collapse.
- Every `release: published` consumer filters `!github.event.release.prerelease` and the tag regex, so a published nightly prerelease can never redeploy the site.

`bundle-release.yml` loses its `release: published` trigger and its `draft: true` attach; it becomes a `workflow_call` whose outputs flow to `manifest`.

### 2.3 Build matrix sharding and the 30/180 caps

| Job | Today | New | Expected wall time (ESTIMATE, MEDIUM) |
|-----|-------|-----|----|
| CLI build | 1 job/target, 5 serial fat-LTO links, cancelled at 180 | 1 job per (target, package); packages: `vox-cli` (+`heavy-retrieval`), `vox-ml-cli`, `vox-langtool`, `vox-lsp`, `voxup`. Needs `vox ci release-build --package <one>` (already supports Vox/Mens/Langtool/Lsp; add `Voxup`) | 40-90 each (measured fat-LTO of one binary: 86 min per sibling jobs in `release-installers.yml` comments) |
| MSI / DEB / brew | rebuild vox-cli | consume artifact, `--no-build` | 5-15 |
| Bundles x14 | rebuild vox-cli x14 | consume artifact + plugin zips, `vox bundle build` | 3-8 each |
| GUI sidecars | rebuilt in `stage-tauri-sidecars` | `stage-tauri-sidecars` gains `from-artifacts: <dir>`; GUI job only builds the Tauri shell | 60-120 |
| dist-verify | rebuild vox | test the artifact (`VOX_DIST_BIN`); `cargo test -p vox-cli --test dist_binary_e2e` still compiles the test harness at non-dist profile, so keep it a separate Linux job | 20-40 |
| plan/manifest/attest/stage/promote | n/a | 5-20 each | |

Rules kept: no job above 180 min; `release.yml` as a whole may run longer than 180 because the cap is per job. If any single (target, package) link still exceeds ~150 min on macOS Intel, drop `x86_64-apple-darwin` for 0.6.0 (user-visible decision; install.sh already has an explicit unsupported-target message pattern) rather than raise the cap. Seed the dist-profile dependency graph in `cache-seed.yml` (B16) from `main` so tag runs restore it (caches written on the default branch are readable from tag refs; MEDIUM). Release-only checkouts can be `fetch-depth: 1` because the build number is injected (2.5); only `plan` and `release-prepare` need full history.

CUDA: keep `continue-on-error` only on plugin jobs that no manifest cell depends on. The manifest generator treats a missing plugin asset as "this ML cell is absent", and `release-manifest` fails if a cell that `profiles/catalog` says must exist is missing and not on an explicit allow-list (`contracts/release/allowed-missing.v1.yaml`, USER-AUTHORIZED edits). That replaces the "wait for continue-on-error jobs so checksums include their zips" hack. Windows CUDA: either add the job or delete `windows-x86_64` from `Plugin.toml`; decide in the CUDA phase (hosted Windows + CUDA toolkit is unproven, LOW).

### 2.4 The release manifest (aligned with Features, with four amendments)

**Verdict: adopt `release-manifest.json` as the single contract.** Features is right that every consumer currently re-parses asset names, which is exactly the bug class B4/B6. Amendments:

1. **Generated from the real files after signing, not from profiles alone.** `vox ci release-manifest --assets <dir> --profiles contracts/distribution/profiles.v1.yaml --catalog crates/vox-plugin-catalog/catalog.toml` hashes the bytes that will ship. It then asserts both directions: every file is described; every tier/bundle/ML cell required by profiles+catalog resolves to a real file (or an allow-listed gap). `distribution-parity.yml` runs the same assertion against a fixture on PRs; it cannot run the real one because the assets only exist at release time.
2. **Resolved by redirect URL from the release itself, never via the website.** `https://github.com/vox-foundation/vox/releases/latest/download/release-manifest.json` (stable), `.../releases/download/vX.Y.Z/release-manifest.json` (pinned). No API call, no JSON parsing in `sh`, no rate limit, no dependence on docs-deploy having run. voxlang.org is a consumer. Nightly resolves via one API list filtered by `tag_name ^nightly-` (60 req/h unauthenticated is acceptable for a developer channel).
3. **`checksums.txt` is derived from the manifest, kept for `sha256sum -c` and back-compat.** One generator, one name (fixes B6).
4. **No shared Rust crate for the types.** A new `vox-release-manifest` crate would need a layer in `layers.toml`, a publish slot, and a `crate-edges` exception for voxup (USER-AUTHORIZED-ONLY per AGENTS.md). Instead: the contract is `contracts/distribution/release-manifest.v1.schema.json`; voxup owns a small serde struct (defactor policy), `vox-cli-ci` owns the generator's struct, and a golden-file test in both crates validates a shared fixture against the schema. If the user prefers the shared crate, that is one authorization away; flag it.

Shape (schema_version 1):

```json
{
  "schema_version": 1,
  "tag": "v0.6.0", "version": "0.6.0", "channel": "stable",
  "build_number": 5123, "commit": "<sha>", "published_at": null,
  "min_voxup": "0.6.0",
  "assets": [
    { "name": "vox-v0.6.0-x86_64-unknown-linux-gnu.tar.gz", "kind": "cli",
      "binary": "vox", "target": "x86_64-unknown-linux-gnu", "sha256": "...", "size": 0,
      "signed": "none|apple-notarized|authenticode" },
    { "name": "axis-v0.6.0-universal-apple-darwin.tar.gz", "kind": "axis", "...": "..." },
    { "name": "mens-candle-cuda-v0.6.0-linux-x86_64.zip", "kind": "plugin", "plugin": "mens-candle-cuda",
      "plugin_triple": "linux-x86_64", "...": "..." },
    { "name": "Vox-0.6.0-x64.msi", "kind": "msi" }, { "name": "vox-cli_0.6.0-1_amd64.deb", "kind": "deb" },
    { "name": "sbom.spdx.json", "kind": "sbom" }, { "name": "checksums.txt", "kind": "checksums" }
  ],
  "tiers": { "minimal": { "binaries": ["vox-langtool"], "bundle": "vox-base", "desktop": false } },
  "ml": { "cuda": { "plugin": "mens-candle-cuda", "targets": ["x86_64-unknown-linux-gnu"], "status": "beta",
                    "hardware_verified": "evidence/gpu-smoke-2026-12-xx.json | null" },
          "metal": { "...": "..." }, "cpu": { "...": "..." }, "none": {} },
  "channels": { "brew": "vox-foundation/vox/voxlang", "scoop": "vox-foundation/vox/vox", "winget": "VoxFoundation.Vox",
                "cargo": ["voxup"], "ghcr": "ghcr.io/vox-foundation/vox" }
}
```

Consumers and what each reads:

| Consumer | Reads | Replaces |
|----------|-------|----------|
| `voxup install --version/--channel/--ml/--plan` | `assets` filtered by host target + tier binaries + `ml` cell; sha256 | `asset_name()` string builders, `checksums.txt` parse, B4/B6/B8 |
| `scripts/install.sh`, `install.ps1` | `release-manifest.json` only to find the voxup asset + hash (stay thin; delegate to voxup) | GitHub API JSON scraping with `tr`/`grep` (B7) |
| voxlang.org `/download` and install snippets | manifest at build time (2.8) | hardcoded versions |
| Homebrew/Scoop/winget generators | `assets` URLs + sha256 | hand-edited hashes (`packaging/winget` is a template of zeros today) |
| Release notes / news | `assets`, verification block | |
| Docker build | voxup install of `version` | |

**Tier archive layout fix (B4):** `release-build` keeps per-binary archives (they are what Homebrew/Scoop/cargo-binstall want), and voxup is changed to fetch one asset per tier binary from the manifest (`binary` field). This is a voxup change, not a packaging change, and it is the smaller edit. Do not restructure the archives into a combined tier tarball (Features anti-feature: combinatorial assets).

### 2.5 Version SSOT, dev and nightly schemes (scope items 10-13)

**Identities.** Keep three, derive everything else:

| Name | Meaning | Source | Used for |
|------|---------|--------|----------|
| `core_version` | semver compat identity | `Cargo.toml [workspace.package] version` | `CARGO_PKG_VERSION`: plugin host version check (`vox-plugin-host/src/lib.rs` uses `env!("CARGO_PKG_VERSION")`), `Plugin.toml [plugin] version` equality, `vox upgrade`/update-notify ordering, crates.io |
| `build_number` | monotonic integer | `plan` job: `git rev-list --count <commit>` on a full clone, passed as `VOX_BUILD_NUMBER` | display, nightly ordering, MSI 4th field |
| `display_version` | what `vox --version` prints | `vox-build-meta` | humans, bug reports |

**Scheme:**

| Build | `core_version` (Cargo) | Tag | `display_version` | Ordering |
|-------|------------------------|-----|-------------------|----------|
| dev (main) | `0.7.0-dev` (and `0.6.0-dev` from now until v0.6.0) | none | `0.7.0-dev+build.5123 (abc1234)` | `-dev` < `-nightly` < `-rc` < release (semver identifier order) |
| nightly | same as dev (Cargo untouched) | `nightly-20261211` | `0.7.0-dev+build.5123 (abc1234) nightly 2026-12-11` | by `build_number` from manifest, not semver |
| RC | `0.6.0-rc.1` (a one-line bump PR) | `v0.6.0-rc.1` | `0.6.0-rc.1+build.5130 (def5678)` | semver |
| release | `0.6.0` | `v0.6.0` | `0.6.0+build.5140 (9a0b1c2)` | semver |

Why nightlies do NOT stamp a different `CARGO_PKG_VERSION`: the plugin host rejects a plugin whose manifest version differs from the host's compile-time version. If a nightly stamped `0.7.0-nightly.X` into the host, every `Plugin.toml` would need the same stamp at package time (the `package-plugin` action would have to rewrite manifests). Leaving `core_version` alone means host and plugins from one build agree by construction, and ABI drift between nightlies is already guarded by `Plugin.toml abi-version`. Nightlies and plugins are always installed from the same manifest, never mixed.

Cutting a release: `release-prepare` gains `bump: release|rc|post-release`. `release`: `0.6.0-dev` -> `0.6.0` (or `-rc.N` -> `0.6.0`). `post-release` (run immediately after tag): `0.6.0` -> `0.7.0-dev`. `ssot_probe --write` already rewrites the 13 restatements (path deps, `clients/*` npm). Extend `ssot_probe` to be the complete version-SSOT checker and add: `crates/vox-gui/tauri.conf.json` (`"version": "0.6.0"` literal today), every `Plugin.toml` `[plugin] version`, `packaging/winget` (becomes generated; delete the hand-edited template), docs. `release-prepare` must use an App token or PAT so its PR gets CI (B12); that token is a user-only item.

`version-tag-guard.yml`: compare `Cargo.toml` version to the tag with `v` stripped, **exact** (including `-rc.N`). Delete the strip-prerelease logic and the 2-component exemption.

Per-consumer mapping, all computed once in `plan` and passed as outputs:

| Consumer | Value | Note |
|----------|-------|------|
| CLI `--version` | `display_version` via `vox-build-meta` env | extend `emit()` to also emit `VOX_RELEASE_CHANNEL` (`dev|nightly|rc|stable`) and `VOX_NIGHTLY_DATE` passthrough |
| Plugin.toml | `core_version` (workspace inherits) | no stamping needed |
| MSI / Tauri bundle | `msi_version` = `X.Y.Z` for release; RC: `X.Y.Z.<N>` (MSI compares only 3 fields, see `crates/vox-cli/wix/main.wxs` comment); nightly: no MSI | MSI forbids semver prerelease; pass via `tauri --config` override, not by editing `tauri.conf.json`. Exact Tauri/WiX rule needs phase research (MEDIUM) |
| voxup / manifest | `version`, `channel`, `build_number`, `tag` | |
| docs | manifest (2.8) | |
| crates.io | `core_version` of stable tags only | RCs and dev are never published (publishing is irreversible) |
| `vox-build-meta` | already shallow-aware: `VOX_BUILD_NUMBER` env wins, shallow clone yields `dev` not a lying `1` | keep; the change is that CI always sets it explicitly from `plan` |

Caveat on `build_number`: `rev-list --count` is monotonic along `main` only. Nightlies always build `main`, so channel ordering is safe; do not compare build numbers across a release branch.

### 2.6 voxup and the nightly channel

- New flags on `voxup install`: `--channel stable|nightly` (default stable), `--version <semver>` (accepts bare `0.6.0`, maps to tag), `--ml none|cpu|metal|cuda|auto`, `--plan`, `--release-dir <path>` (read manifest + assets from a local directory; used by `smoke-draft` and by offline installs). `--tag` stays as an alias.
- ML install: do NOT make voxup depend on `vox-plugin-host`. After placing `vox`, voxup runs `~/.vox/bin/vox plugin install <id>` (the host already resolves version and sha256 from its own release's checksums, `FIRST_PARTY_PLUGIN_REPO`). Manifest `ml` cell tells voxup which plugin id and whether the host/target combination is valid; `--plan` prints sizes from the manifest. Verify `vox plugin install` is non-interactive and honours a plugin-dir override during the ML phase. Default `--ml`: `none` for `minimal`/`default`, `auto` for `full` (Features).
- `fetch_latest` stable = newest release where `!draft && !prerelease`; nightly = newest `nightly-*` tag by `published_at`. `update.rs` compares per channel (semver for stable, `build_number` for nightly).
- Nightlies: `nightly.yml`-family job calls the SAME reusables as `release.yml` with `channel: nightly, sign: false` (kills B15), then `gh release create nightly-YYYYMMDD --prerelease --latest=false` (published, not draft), uploads the manifest. A `nightly-prune` step keeps the newest 7 plus the newest of each ISO week for 4 weeks, `gh release delete --cleanup-tag`. Needs `contents: write` in that job only. Nightlies are unsigned and documented as such.
- Installed-by marker (`~/.vox/installed-by` = `voxup|install.sh`) written by voxup so `voxup update` refuses under brew/scoop/winget (Features C).

### 2.7 Signing, attestation, SBOM placement

Order is load-bearing: **build -> sign -> hash/manifest -> attest -> stage**. Hashing before signing produces a manifest that does not describe the shipped bytes.

- `sign-macos` (macos-latest, timeout 45): import Developer ID cert into a temp keychain, `codesign --options runtime` every Mach-O (CLI binaries, `.dylib` plugins), notarize via `xcrun notarytool submit --wait`, re-tar. Bare binaries cannot be stapled; notarization ticket is looked up online. Tauri's own step signs/notarizes `Vox.app` (existing `APPLE_*` env, secrets missing today). Evidence commands go into `smoke-public`: `codesign --verify --strict`, `spctl -a -vv`, `xcrun stapler validate` (for the .app/.dmg).
- `sign-windows` (windows-latest only; the Azure action is Windows-runner only, MEDIUM): `.exe`, `.dll`, MSI. `release-gui.yml`'s existing step signs `target/release/bundle/msi` only and is gated on a secret; make "signing requested" a plan output and fail (not warn) if requested and secrets absent. Evidence: `signtool verify /pa`, `Get-AuthenticodeSignature`.
- `attest`: `actions/attest-build-provenance` + `actions/attest-sbom` on the final asset set; permissions `id-token: write`, `attestations: write` on this job only. `workflow_permissions_guard.rs` writer table needs rows for every new writer job.
- SBOM: required. Drop `continue-on-error`; keep SPDX via anchore, delete the commented CycloneDX stub.
- User-only prerequisites (secrets and accounts) are isolated behind `plan.outputs.sign`: with `skip_sign=true` dispatch the pipeline builds, manifests, drafts and smokes unsigned, so engineering proceeds while enrollment completes.

### 2.8 Docs version-awareness and the drift gate

**Site data flow (scope items 7, 8):**

```
release-manifest.json (release asset)
   │  fetched by docs-deploy at build: latest stable + index of all published stable/rc manifests
   ▼
docs-astro/src/data/release/{latest.json, index.json}   (generated, gitignored; fixture committed for offline/PR builds)
   ├─ /download page          static render: OS detect + tier x ML picker (valid cells only) + older versions list
   ├─ <InstallCommand/> MDX   install snippets by channel, version from manifest, never literal
   ├─ version badge + Banner  "docs for X, latest is Y" (Banner.astro exists)
   ├─ /news/<tag>             from docs/news/YYYY-MM-DD-vX.Y.Z-release.md (created in the release PR)
   └─ /install.sh, /install.ps1  from scripts/ (today docs-astro/public/voxup[.ps1] mirrored copies enforced by a test)
```

- `docs-deploy.yml` changes: `release: [published]` + `workflow_dispatch.release_tag`; a `fetch-release-data` step (uses `releases/latest/download/...`, fixture fallback with a warning on main pushes, hard fail when `release_tag` is set); build/deploy/smoke jobs unchanged. A site built from `main` is labelled "main (0.7.0-dev)" by the banner when `core_version` differs from `latest.version`. Smoke test (`tests/smoke.spec.ts`) gains: `/download` lists the just-published tag and the install snippet contains it.
- Per-page `since:` / `until:` frontmatter (schema in `vox-doc-pipeline` lint; no bulk backfill, per the facet-backlog rule). Absence means "applies to the latest released version". `since` newer than the latest release marks the page as unreleased and exempts it from the drift gate.
- Full per-version snapshots: ship the mechanism only. The release job stores `docs-site-<major.minor>.tar.zst` as a release asset; `docs-deploy` merges stored snapshots under `/v<major.minor>/` and the switcher renders when the index has two or more. Populate at 0.7 (agree with Features; Starlight has no native versioning and `starlight-versions` multiplies a ~930-page build against fixed caps).
- Install-snippet lint (extend `vox-doc-pipeline`): fail on `v?\d+\.\d+\.\d+` inside install fences.
- **Drift gate against the published binary:**
  1. Refactor `docs_cli_claims.rs`: make `CliSurface` `Serialize/Deserialize`; split `cli_surface(root)` (builds from source clap + `command_registry`) from `run(root, surface)`.
  2. New `vox ci cli-surface --json` (emits the surface of the running binary).
  3. `drift-released` job (pre-`promote`, on `smoke-public` runner): install the published `vox` through voxup at the exact tag, dump the surface, check out the TAG's docs, run `vox ci docs-cli-claims --surface surface.json` plus `tutorial-verify.vox` and `vox-drift-check`. Failure blocks `promote` (release stays a hidden prerelease; fix forward).
  4. Scheduled variant in `docs-drift-refresh.yml`: docs on `main` vs the latest stable binary, honouring `since:` exemptions. Failure files the existing nightly-failure issue; it never blocks a release.

### 2.9 Fan-out channels

All start `needs: promote`, are idempotent on re-run, and are verified by a live install in `smoke-channels`.

| Channel | Mechanism | New component | User-only prerequisite |
|---------|-----------|---------------|------------------------|
| crates.io | `cargo publish` leaf-first over `_public.toml` order for the voxup closure (`vox-mesh-types`, `vox-crypto`, `vox-scaling-policy`, `vox-bounded-fs`, `vox-secrets`, `vox-plugin-types`, `vox-plugin-api`, `vox-plugin-sdk`, `voxup`). Reconcile `profiles.v1.yaml publish.crates` with `_public.toml` (B10) and make `publish.enabled` true only from the release PR. Add `[package.metadata.binstall]` to `voxup` so `cargo binstall voxup` resolves `voxup-v{ version }-{ target }.tar.gz` (existing asset name; zip override for Windows). A `cargo publish --dry-run -p <crate>` job runs on the release PR | `release-fanout.yml` job | `CARGO_REGISTRY_TOKEN` (first publish of a new name needs a token; trusted publishing is for existing crates, LOW) |
| Homebrew | generate `Formula/voxlang.rb` (token `voxlang`; `vox` collides with a music player per installation.md) from the manifest; push to `vox-foundation/homebrew-vox` | `vox ci render-formula` | tap repo + `HOMEBREW_TAP_TOKEN` |
| Scoop | generate `bucket/vox.json` into `vox-foundation/scoop-vox` | `vox ci render-scoop` | bucket repo + token |
| winget | `wingetcreate update VoxFoundation.Vox --urls <signed MSI> --submit` from the manifest; delete the zero-hash template in `packaging/winget` | job | `WINGET_TOKEN` PAT; winget-pkgs review latency is external, so the channel is "submitted", not "shipped", until its own smoke passes |
| ghcr | `docker/build-push-action`, `Dockerfile` that `curl install.sh \| sh -s -- --version $V --no-modify-path` (so building the image re-proves the installer); tags `X.Y.Z`, `X.Y`, `latest`; provenance attest; linux/amd64 only (no aarch64 binary) | `packaging/docker/Dockerfile`, job (`packages: write`) | org package visibility |
| voxlang.org | `gh workflow run docs-deploy.yml -f release_tag=$TAG` + sibling `../voxlang.org` sync (mechanism unclear, see Gaps) | | `CF_*` exist |
| news | file created in release PR, deployed by docs-deploy | | |

### 2.10 Test architecture

Principle: a channel is "done" only when a job on a clean runner installed it from the PUBLISHED artifact and ran `vox --version` equal to the tag, `vox doctor`, and an uninstall. `release-smoke.yml` is a reusable workflow with `inputs: {tag, source: draft|public|channel, channel_filter}`.

| Stage | When | What it proves | Where |
|-------|------|----------------|-------|
| PR gates (cheap) | every PR | manifest schema + golden fixture; `distribution-parity`; `release_build` contract tests; `actionlint`; `release-plan` unit tests (version schemes); `cargo publish --dry-run` only on release PRs | hosted, <30m |
| `smoke-draft` | pre-approval | voxup `--release-dir` installs every tier x host OS from downloaded draft assets; manifest <-> files bijection; hashes; signatures present | linux/mac/windows, <30m each |
| `smoke-public` | after hidden publish | `install.sh` on ubuntu-latest + macos-latest; `install.ps1` on windows-latest; `voxup install minimal|default|full --ml none` (3 tiers x 3 OS); `.deb` on ubuntu-24.04 and 22.04 (glibc floor); `.msi` silent install/uninstall; `codesign/spctl/stapler`, `signtool` | clean runner, fresh `HOME`, no cargo toolchain on PATH for the install step |
| `smoke-channels` | after promote | `cargo install voxup --locked` + `cargo binstall voxup`; `brew install`; `scoop install`; `docker run ghcr.io/.../vox`; winget (separately, when the winget-pkgs PR merges) | per-channel runner |
| ML (hosted) | `smoke-public` | `--ml cpu` on linux; plugin files present, host loads the manifest and passes the version/ABI check; Metal and CUDA are install-only (no GPU in hosted VMs; Metal availability on Apple VM runners is limited, MEDIUM) | |
| GPU on user hardware | before `promote` for any CUDA/Metal claim | **`vox run scripts/release/gpu-smoke.vox --tag vX.Y.Z`** (VoxLang-first rule: no new `.sh`/`.ps1`), run on the user's NVIDIA box: `voxup install full --ml cuda --version X`, `vox doctor` hardware probe, a short MENS train/infer step; writes `gpu-smoke-<os>-<date>.json` | the user attaches the JSON to the RC GitHub issue; the release PR commits it under `contracts/release/evidence/` and `ml.cuda.hardware_verified` in the manifest points to it (null = docs say "built, not hardware-verified"). The exact smoke command depends on what `vox ml`/MENS exposes today; confirm in the CUDA phase |
| Post-release drift | `drift-released` | docs vs published binary | see 2.8 |
| Existing E2E steps in `release-installers.yml` | | currently `workflow_dispatch` opt-in only | fold into `smoke-public` and delete the opt-in input |

Failure policy after hidden publish: do not delete or yank; leave it a prerelease, open a `release-blocked` issue, fix forward with the next RC/patch tag. (If GitHub immutable releases are enabled on the repo, post-publish edits are restricted, so enable them only after v0.6.0 ships and the first promote path has been exercised; MEDIUM.)

---

## 3. New vs modified components

### New

| Component | Path |
|-----------|------|
| Orchestrator | `.github/workflows/release.yml` |
| Smoke reusable | `.github/workflows/release-smoke.yml` |
| Fan-out workflow | `.github/workflows/release-fanout.yml` (or jobs in release.yml; separate file keeps `contents: write` / `packages: write` scoped) |
| Nightly prune | step/job in the nightly workflow |
| Plan generator | `vox ci release-plan` in `crates/vox-cli/src/commands/ci/release_plan.rs` (version schemes, tag regex, outputs) |
| Manifest generator | `vox ci release-manifest` in `.../ci/release_manifest.rs` |
| Manifest schema + fixture | `contracts/distribution/release-manifest.v1.schema.json`, `contracts/distribution/fixtures/release-manifest.sample.json` |
| Allowed-gap ledger | `contracts/release/allowed-missing.v1.yaml` (USER-AUTHORIZED edits) |
| Formula/Scoop renderers | `vox ci render-formula`, `vox ci render-scoop` |
| CLI surface dump | `vox ci cli-surface --json` |
| `/download` page + `<InstallCommand/>` + release-data loader | `docs-astro/src/pages/download.astro`, `docs-astro/src/components/InstallCommand.astro`, `docs-astro/src/utils/release-data.mjs`, `docs-astro/src/data/release-fixture.json` |
| Dockerfile | `packaging/docker/Dockerfile` |
| GPU smoke script | `scripts/release/gpu-smoke.vox` |
| Evidence dir | `contracts/release/evidence/` |
| Tap/bucket repos | `vox-foundation/homebrew-vox`, `vox-foundation/scoop-vox` (user-only creation) |

### Modified

| Component | Change |
|-----------|--------|
| `release-binaries.yml` | `push: tags` -> `workflow_call`; matrix (target x package); drop `publish` job; dist-verify tests the artifact |
| `release-installers.yml` | `workflow_call`; MSI/DEB `--no-build`; drop brew rebuild; drop `publish`; fold E2E into smoke |
| `release-gui.yml` | `workflow_call`; sidecars from artifacts; drop `publish`; fail on missing signing when requested |
| `bundle-release.yml` | `workflow_call`; no rebuild; no `release: published` trigger; no `draft: true` attach |
| `nightly-artifacts.yml` | call the same reusables; publish prerelease (not draft) + prune; keep `nightly-YYYYMMDD` ref |
| `version-tag-guard.yml` | new glob; exact version equality; delete GSD special case |
| `release-prepare.yml` | `bump: release|rc|post-release`; App token; writes news stub; `publish.enabled` |
| `docs-deploy.yml` | `release` + dispatch inputs; release-data fetch; smoke assertions |
| `docs-drift-refresh.yml` | add released-binary mode |
| `distribution-parity.yml` | also validate manifest schema + fixture; paths include `contracts/distribution/**` (already) and the schema |
| `cache-seed.yml` | seed `--profile dist` |
| `crates/voxup/src/{main,channel,install,install_plan,download,update}.rs` | flags, manifest resolver, per-binary assets, channels, `--release-dir`, installed-by marker |
| `crates/voxup/profiles.v1.yaml` + `contracts/distribution/profiles.v1.yaml` | reconcile publish set with `_public.toml`; add `ml:` axis and valid-target matrix (keep the two copies identical; parity test exists) |
| `crates/voxup/Cargo.toml` | `[package.metadata.binstall]` |
| `crates/vox-cli/src/commands/ci/release_build.rs` | `--package voxup`; many embedded workflow-contract tests (`release_binaries_workflow_matrix_matches_ssot`, `publish_job_is_gated_on_dist_verification`, `workflow_plugin_zips_match_their_plugin_manifests`, `bundle_release_matrix_matches_plugin_catalog`, `release_workflows_pin_the_toolchain`) must be rewritten against the new job layout, not deleted |
| `crates/vox-cli/tests/ci_workflow_contract.rs`, `crates/vox-cli-ci/src/workflow_{policy,permissions,concurrency}_guard.rs` | rows for new workflows/jobs; `id-token`/`attestations`/`packages: write` writers |
| `crates/vox-build-meta/src/lib.rs` | emit channel + nightly date; explicit-number path unchanged |
| `crates/vox-cli-ci/examples/ssot_probe.rs` | cover tauri.conf, Plugin.toml set, news/winget generated files |
| `crates/vox-cli/src/commands/ci/docs_cli_claims.rs` | serializable surface, external surface input |
| `.github/actions/stage-tauri-sidecars`, `.github/actions/package-plugin` | from-artifacts mode; nothing else |
| `scripts/install.sh`, `scripts/install.ps1`, `docs-astro/public/voxup[.ps1]` | manifest-based resolution, `--version`/`--channel` passthrough; keep the byte-identical mirror test green |
| `docs/src/reference/installation.md` | generated sections; remove "not working end-to-end" text only after smoke passes |
| `packaging/winget/` | replaced by generated output |
| GSD tooling config (outside repo) | milestone tag prefix `milestone-v` |

---

## 4. Build order

Dependencies drive it; user-only items are front-loaded so they run in parallel.

| Order | Phase | Depends on | Notes |
|-------|-------|-----------|-------|
| 0 | **Precondition: nightlies green** (separate session; roadmap Phase 650) | none | Release reuses the nightly path (B15), so a red nightly means an untrustworthy release path |
| 0 | **User-only, start immediately**: Apple Developer enrollment, Azure Artifact Signing identity validation, `CARGO_REGISTRY_TOKEN`, tap/bucket repos, `WINGET_TOKEN`, GitHub App for release-prepare, `release-publish` environment reviewers | none | Long external lead times; pipeline runs unsigned (`skip_sign`) until they land |
| 1 | **Safety and namespaces**: narrow triggers on all 4 workflows, new `version-tag-guard`, GSD tag prefix change | none | One small PR; must land before v11.6 closes |
| 2 | **Version SSOT**: `release-plan`, dev scheme (`0.6.0-dev`), `ssot_probe` extension, `vox-build-meta` channel emit, tauri/MSI mapping, `release-prepare` bumps | 1 | Everything downstream consumes plan outputs |
| 3 | **Build graph repair**: shard CLI matrix, no-rebuild consumers, plugin set (fix CUDA, decide Windows CUDA, macOS Intel decision), dist cache seed | 2 | Biggest schedule risk (B2/B3/B9). Prove each shard under 180 on a dispatch dry-run before anything else |
| 4 | **Manifest + voxup**: schema, generator, voxup resolver/flags/per-binary assets/`--release-dir`/channel, `install.sh/ps1`, parity gate | 3 for real assets; schema and voxup work can start at 2 against the fixture | Fixes B4/B6/B7/B8 |
| 5 | **Stage and verify**: `release.yml` orchestrator through `stage-draft` + `smoke-draft`; SBOM-required; attest; RC dry run `v0.6.0-rc.1` to a draft | 3, 4 | First time the whole graph runs end to end; expect several RC iterations |
| 6 | **Signing**: macOS + Windows sign jobs, evidence checks | 5 and user accounts | Parallel with 7 once accounts exist |
| 7 | **Publish path**: approval environment, hidden publish, `smoke-public`, promote | 5 | RC published for real here (first live install proof) |
| 8 | **Docs/site**: `/download`, `<InstallCommand/>`, release-data, docs-deploy triggers, `since/until`, banner, news, install-literal lint | 4 (manifest) | Can start at 4 against the fixture; the live trigger is proven at step 7 |
| 9 | **Drift gate**: `docs_cli_claims` refactor, `cli-surface`, `drift-released`, scheduled variant | 7 | |
| 10 | **Fan-out**: crates.io (dry-run on PR earlier), Homebrew, Scoop, winget, ghcr, each with `smoke-channels` | 7 | Independent; order by prerequisites arrival |
| 11 | **GPU smoke on user hardware** | RC with CUDA plugin from 3/7 | Evidence committed before final release PR |
| 12 | **Nightly channel**: publish-not-draft, prune, `voxup --channel nightly` | 4, 3 | Can ship after v0.6.0 if time-boxed; scheme itself lands in 2 |
| 13 | **Cut `v0.6.0`**: release PR (`0.6.0-dev` -> `0.6.0`), tag, approve, promote, fan-out, `post-release` bump to `0.7.0-dev` | all | |

Critical path: 1 -> 2 -> 3 -> 5 -> 7 -> 13. Steps 4 and 8 overlap with 3 using fixtures.

---

## 5. Anti-patterns to avoid

| Anti-pattern | Why | Instead |
|--------------|-----|---------|
| Rebuilding vox-cli per consumer | B3: six fat-LTO builds, no guarantee tested == shipped | Build once per (target, package); everything else consumes artifacts |
| Relying on `release: published` from automation | GITHUB_TOKEN-created events do not trigger workflows (MEDIUM) | Explicit `gh workflow run` / `needs:` in the same run; keep the event as a secondary trigger for manual publishes |
| Hashing before signing | Manifest lies about shipped bytes | Sign, then `release-manifest` |
| Installer scraping GitHub API JSON or website pages | B6/B7 bug class | `releases/{latest/,}download/release-manifest.json` |
| Website as source of truth for the installer | Docs deploy failure would break installs | Site is a consumer |
| `continue-on-error` on release inputs | Silent partial releases | Allow-list ledger + generator failure |
| Stamping nightly into `CARGO_PKG_VERSION` | Breaks plugin host version equality | Nightly identity in tag + manifest + display string only |
| Publishing RCs/dev builds to crates.io | Irreversible, pollutes `^` resolution | Stable tags only |
| New shared manifest-types crate without authorization | Needs layer assignment and a USER-AUTHORIZED crate-edge exception | Schema contract + two golden-tested structs |
| New `.sh`/`.py` glue for smoke/GPU/render steps | VoxLang-first policy | `.vox` scripts via `vox run`, or Rust `vox ci` subcommands |
| Treating the GUI/MSI version as semver | MSI rejects prerelease | `msi_version` mapping from `plan` |

---

## 6. Scalability / operating considerations

| Concern | v0.6.0 | Later |
|---------|--------|-------|
| Hosted macOS minutes | ~20 CLI shards x up to 90 min per release plus daily nightly | Nightly could reduce to linux+mac arm64 only if cost matters (public repo, so free minutes today) |
| Release assets per release | ~60-80 (4 targets x 5 binaries, plugins, 14 bundles, GUI, installers) | Consider dropping 14 bundle tarballs to the ones the manifest advertises |
| Docs snapshots | none populated | Per-minor tarball assets + merge at deploy |
| Rate limits | manifest by redirect, no API for stable | Nightly list endpoint only |
| Retention | nightly: 7 + 4 weekly | |

## 7. Gaps and flags for phase research

- crates.io first-publish auth: token vs trusted publishing (LOW).
- Tauri/WiX exact version rule for RC and the 4th MSI field (MEDIUM).
- Whether Metal is usable inside hosted macOS arm64 VMs (MEDIUM; affects whether Metal is install-only in CI).
- CUDA hosted build failure root cause (unread logs) and Windows CUDA decision.
- What the existing `vox ml` / MENS surface offers for a short GPU smoke; exact command to put in `gpu-smoke.vox`.
- How `../voxlang.org` sibling repo is kept in sync today (AGENTS says sync; mechanism not found in this repo's workflows). If it is a mirror, `release.yml` needs a dispatch to it.
- Immutable-releases setting on `vox-foundation/vox`: check before designing post-publish edits.
- Whether `vox plugin install` is fully non-interactive and offline-capable for `voxup --ml`.
- GSD tooling config for `milestone-v` tags (outside this repo).
- `release-manifest` signing with an ed25519 key (Features defers; attestations cover authenticity for 0.6.0).

## Sources

- Repo files listed at the top (HIGH, read directly 2026-12-11).
- `.planning/workstreams/public-release-v116/MILESTONE-CONTEXT.md` and `.../research/FEATURES.md` (this milestone).
- GitHub behaviours noted MEDIUM from prior knowledge, not re-verified this session: events created with `GITHUB_TOKEN` do not start workflows except `workflow_dispatch`/`repository_dispatch`; tag filter glob syntax; branch-cache readability from tag refs; immutable releases; Azure signing action Windows-only (also stated in FEATURES.md sources).
