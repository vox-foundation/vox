# Domain Pitfalls

**Domain:** First public multi-platform release of an existing 144-crate Rust + Tauri 2 workspace with dylib plugins (Vox v0.6.0)
**Milestone:** v11.6 First Public Release
**Researched:** 2026-12-11
**Overall confidence:** MEDIUM-HIGH. Repo-specific findings were verified against the repo and run 47246199184 (HIGH). External-platform rules are tagged individually. Items marked LOW/MEDIUM come from memory or community posts, so re-check them in the owning phase before acting.

## Phase labels used below

These are suggested labels for the roadmapper, not final phase numbers.

| Label | Scope |
|-------|-------|
| **P0 Nightly green** | Roadmap Phase 650: all nightlies green, nightly-failure issues closed (precondition for any release phase) |
| **P1 Release hygiene** | Tag namespace, triggers, stale tags, draft/publish gate, checksum naming, version scheme, build-number source, nightly retention |
| **P2 Build matrix** | glibc baseline, CUDA, Intel-mac, LTO time, cache budget |
| **P3 Signing** | Apple + Azure enrollment and signing, order of operations |
| **P4 crates.io** | The voxup closure and plugin SDK crates |
| **P5 Plugin distribution** | Plugin ABI, version coupling, dylib signing |
| **P6 Channels** | Homebrew, Scoop, winget, ghcr |
| **P7 Site + docs** | voxlang.org /download, versioned docs, drift gate |
| **P8 Live proof + publish** | rc rehearsal, then v0.6.0, live installs |

## Verified repo facts that drive the ranking

These were checked on 2026-12-11. They are why the "Critical" list below is ordered the way it is.

1. **A stale `v0.6.0` tag already exists on origin.** It is an annotated tag, object `eefaad4`, pointing at `b81ef6991` (2026-05-26, "complete @endpoint hard-remove"). `v0.6.0-rc.4748` and `v0.0.0-test` also exist. Pushing or re-pushing `v0.6.0` would build May code. Moving a tag after anyone has fetched it is hostile.
2. **`ubuntu-latest` is now Ubuntu 26.04** (image `ubuntu-26.04`, glibc 2.43 per the run log header). Every Linux artifact in `release-binaries.yml` and `release-installers.yml` is built there.
3. **The CUDA failure is an apt failure, not a compile failure.** In run 47246199184, `Jimver/cuda-toolkit@v0.2.36` with `method: network` ran `sudo apt-get -y install cuda-12-4` and exited 100 on the 26.04 image. Nothing compiled. My inference is that NVIDIA's repo has no CUDA 12.4 packages for that distro. Confirm in the log before choosing a fix.
4. **macOS is already at the cap on arm64.** `aarch64-apple-darwin` succeeded in 2h55m (01:47 to 04:42), 5 minutes under the 180-min cap. `x86_64-apple-darwin` was cancelled at 3h00m. The `dist` profile uses `lto = "fat"`. This is not an Intel-only problem. Any new dependency or feature tips arm64 over the cap too.
5. **Three workflows write to one release, with three different checksum filenames.**
   - `release-binaries.yml` writes `checksums.txt`.
   - `release-installers.yml` writes `checksum.txt` (darwin tarball only).
   - `release-gui.yml` writes `axis-checksums.txt`.
   - `scripts/install.sh` fetches `${tag}/checksums.txt` and refuses to install if it is missing. The draft v9.8 assets contain only `checksum.txt`, so install.sh would hard-fail against that asset set. `voxup` has the same hard dependency on `checksums.txt` (`channel.rs`).
6. **`tauri.conf.json` has `"windows": {}`**, no `signCommand`. There is no macOS entitlements file under `crates/vox-gui/`. `externalBin` bundles two sidecars, `vox` and `vox-ml-cli`.
7. **Plugin ABI has a range, but the plugin manifest does not.** `VOX_PLUGIN_ABI_VERSION = 13` and `VOX_PLUGIN_ABI_MIN_SUPPORTED = 12` allow a rebuild-free range. AGENTS.md also says `load_code_plugin` refuses any `[plugin] version` that differs from the workspace version. Together these mean the ABI range is moot for patch releases (see Pitfall 11).
8. **voxup's publish closure is clean on one risky point.** Workspace deps for the 6-crate closure and the SDK crates already carry `version = "0.6.0"` next to `path`. None of them depend on `workspace-hack`. `vox-plugin-catalog` is a path-only **dev-dependency** of voxup, which `cargo publish` strips (OK).
9. **Two copies of the distribution SSOT exist:** `contracts/distribution/profiles.v1.yaml` and `crates/voxup/profiles.v1.yaml` (the latter is `include_str!`-ed). The published crate carries whichever copy was in the crate dir at publish time.

---

## Critical Pitfalls

Mistakes that cause a wrong, unrecoverable, or user-visibly broken public release.

### Pitfall 1: Cutting `v0.6.0` on top of the stale `v0.6.0` tag
**What goes wrong:** Someone runs the release flow and the tag already exists. Options are all bad: the push is rejected; a force-push moves a tag mirrored to forks and caches; or the existing tag is built, shipping May-2026 code as "0.6.0". `version-tag-guard` will pass because the May commit also had `version = "0.6.0"`. It checks the tag against Cargo.toml *at the tagged commit*, not against main.
**Why it happens:** `0.6.0` was a workspace version for months before any release, and an rc tag was pushed once.
**Consequences:** Wrong code shipped under the first public version. Once crates.io has `0.6.0` it can never be re-published, so a bad first publish forces `0.6.1` as the "real" first version.
**Prevention:**
- Before anything else, decide the real first tag. The cleanest is to delete the three stale remote tags (`v0.6.0`, `v0.6.0-rc.4748`, `v0.0.0-test`). Nothing was ever published from them.
- Rehearse with a fresh `v0.6.0-rc.1` (prerelease) on current main before the real tag.
- Add a tag-guard rule: the tagged commit must be reachable from `origin/main`.
- Add a tag-guard rule: Cargo.toml version at the tag equals the tag core.
- Add a tag-guard rule: the release is cut only by `release-prepare.yml`, never by hand.
**Detection:** `git ls-remote --tags origin 'v0.*'` shows pre-existing tags; the release run's checkout SHA is not `main` HEAD.
**Phase:** P1.

### Pitfall 2: GSD milestone tags and any `v*` trigger firing release workflows
**What goes wrong:** Already happened: v9.8, v9.0, v7.6, v7.5 all fired builds and left drafts. After the namespace move, the dangerous residue is the old `v*` glob in four workflows plus `version-tag-guard`'s special case that *passes* 2-component tags.
**Why it happens:** `on: push: tags: ["v*"]` matches everything. GitHub tag filters are globs, not regex. `v[0-9]+.[0-9]+.[0-9]+*` does not mean "digits"; `+` is a literal-ish quantifier-less char in glob.
**Consequences:** Surprise builds (3h macOS jobs burning minutes), duplicate drafts, and the day someone flips `draft: false` a milestone tag publishes a release.
**Prevention:**
- Use a strict glob pair: `v[0-9]*.[0-9]*.[0-9]*` and exclude milestone shapes with `tags-ignore`. Better, make the first job of every release workflow a regex gate (`^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$`) that fails fast.
- Rename the GSD milestone tags to `milestone-vX.Y` in the planning tooling config *and* delete or rename existing 2-component remote tags (`v6.8`, `v7.5`, ...). Otherwise they remain in `git tag` output forever and `git describe`/git-cliff pick them up as version anchors.
- Remove the "2-component GSD milestone tag" exemption from `version-tag-guard.yml` once the namespace is moved.
- Check `cliff.toml`'s `tag_pattern`. If it does not match only semver tags, the changelog and the version bump computation will treat `v9.8` as the latest tag and compute `9.8.x`.
**Detection:** `gh run list --event push` shows runs for tags that are not 3-component; `git cliff --bumped-version` returns something other than the expected next version.
**Phase:** P1 (must land before any other release work, since every later rehearsal tag is exposed to this).

### Pitfall 3: Draft vs published race, partial-asset publishes, and checksum-name mismatch
**What goes wrong:**
- `/releases/latest` ignores drafts and prereleases, but the moment a release is published it becomes "latest" even if later jobs are still uploading.
- Three workflows each create or upload to the same tag. The common release actions race on "create draft", producing duplicate drafts for one tag, or the last writer wins on a same-named asset.
- Today `install.sh` looks for `checksums.txt` while the macOS installer job emits `checksum.txt` (Fact 5). `voxup` builds its asset name from the compile-time `TARGET`, while the draft uses names like `vox-darwin.tar.gz` and `vox-cli_0.6.0-1_amd64.deb`. Naming is inconsistent across producers and consumers.
- Draft assets are not downloadable anonymously, so any live-install proof against a draft is meaningless. Verification that "passes" against a draft with an authenticated token proves nothing.
- `bundle-release.yml` triggers on `release: published`. Publishing therefore fires further workflows, and with the default `GITHUB_TOKEN` events it will not trigger other workflows, but with a PAT it will. Behavior differs by token type.
- If GitHub "immutable releases" is enabled for the repo, a published release's assets and tag are locked and the tag name can never be reused, even after deletion. A bad first publish then burns the version number. (MEDIUM: GA late 2025; verify the repo setting before the first publish.)
**Why it happens:** Workflows were written to produce drafts, with "promoted by hand" as the plan and no single owner of the release object.
**Consequences:** Users running `curl | sh` right after publish get a 404 on one platform's asset or a checksum failure; package-manager manifests computed from an incomplete asset set bake in wrong hashes.
**Prevention:**
- One orchestrating job owns the release object: it creates the draft once and every producer uploads to it by release ID. Publishing is a separate, final, manually-dispatched job gated on an asset-manifest check.
- Define one manifest (`release-manifest.json`) listing every expected asset (name, size, sha256, target). The publish gate fails unless all expected assets exist. The same manifest feeds the /download page, Homebrew, Scoop and winget generators, and `install.sh`, so naming is defined once.
- Standardize on `checksums.txt` plus a signed manifest. Delete the three bespoke names.
- Do the live-install proof against the **published** `rc` prerelease first. Prereleases are anonymously downloadable but are not `latest`, so the race is harmless.
- Decide immutable-releases deliberately: turn it on only after the rc rehearsal succeeds, and never publish a stable tag before then.
**Detection:** `gh release view <tag> --json assets` count differs from the manifest; `curl -I` on an asset URL from a logged-out shell returns 404; two drafts with the same tag.
**Phase:** P1 (manifest and single owner), P8 (anonymous live-install proof).

### Pitfall 4: Linux glibc baseline is 2.43 because `ubuntu-latest` moved to 26.04
**What goes wrong:** Everything built on `ubuntu-latest` links against glibc 2.43 (Fact 2). Binaries run only on distros with that glibc or newer: effectively Ubuntu 26.04+. Debian 12/13, Ubuntu 22.04/24.04, RHEL/Alma 9 and most WSL distros fail with `version 'GLIBC_2.xx' not found`. The same applies to the `.deb`, the CUDA plugin `.so` (dlopen'd into the host) and the GUI.
**Why it happens:** `ubuntu-latest` is a moving label. The workflow comments still say "ubuntu-latest is nominally 16 GB" from an older era.
**Consequences:** The first-run experience for a large share of Linux users is a loader error. It is a silent break because CI smoke tests run on the same image they were built on.
**Prevention:**
- Pin the runner (`ubuntu-22.04` has glibc 2.35 and is a common baseline). Alternatively build with `cargo-zigbuild --target x86_64-unknown-linux-gnu.2.28` for the CLI binaries. Do not float on `-latest` for shipped artifacts.
- Add a CI gate that inspects each shipped ELF: `objdump -T <file> | grep -o 'GLIBC_[0-9.]*' | sort -V | tail -1` must be at or below the declared baseline. Run it on the CLI binaries, the plugin `.so` files and the GUI binary.
- Declare a minimum distro per artifact. The Tauri 2 GUI needs `webkit2gtk-4.1`, which excludes Ubuntu 20.04 and Debian 11 regardless of glibc.
- Run the live-install test in a container of the *oldest* supported distro, not on the build image.
**Detection:** `ldd --version` on the runner is 2.43; the ELF check above reports `GLIBC_2.4x`.
**Phase:** P2.

### Pitfall 5: CUDA plugin on hosted runners: install failure, then driver/toolkit/arch mismatch at runtime
**What goes wrong (build side):** The current job dies in `apt-get install cuda-12-4` on the 26.04 image (Fact 3). Even once installed, hosted-runner CUDA builds hit: host-compiler support (nvcc supports only a bounded GCC range, and 26.04 ships a very new GCC), disk pressure (full toolkit plus `target/` on a ~14 GB-free runner), and a 3 GB+ download per run.
**What goes wrong (runtime side), which the build cannot catch:**
- `CUDA_COMPUTE_CAP: "80"` embeds sm_80 code only. A GPU older than Ampere (Turing, Volta, Pascal) fails with "no kernel image is available". Newer GPUs work only by PTX JIT and only if the driver is new enough for the PTX ISA version of the toolkit used (a CUDA 12.4 build needs roughly driver 550+; older drivers return `CUDA_ERROR_UNSUPPORTED_PTX_VERSION`). (MEDIUM: from NVIDIA compat rules, not re-fetched.)
- If the cdylib dynamically links `libcudart`/`libcublas`/`libnvrtc`/`libcurand`, loading fails on machines without the CUDA toolkit installed, which is most user machines. "Link libcuda at load time" covers only the driver library.
- The user's one NVIDIA test machine is a single point of failure. A smoke test on it proves one (driver, GPU, distro) tuple.
**Why it happens:** Compiling needs no GPU, so CI goes green or red on the toolchain alone and nothing exercises load-time linkage.
**Consequences:** A release that advertises a CUDA backend that fails to load for many users, or loads and then produces `CUDA_ERROR` on first kernel launch.
**Prevention:**
- Run the build inside an NVIDIA CUDA devel container (`nvidia/cuda:12.x-devel-ubuntu22.04`) as the job container instead of installing on the host. It fixes the GCC/glibc/distro axis in one move and also fixes Pitfall 4 for the plugin.
- Add a post-build gate: `ldd`/`readelf -d` on the `.so` must list only `libcuda.so.1` (and glibc/libstdc++) as non-system needed libs. If cublas/nvrtc are needed, either bundle them with RPATH `$ORIGIN` or load them lazily with a clear error.
- Build for a documented arch list (for example sm_75, sm_80, sm_86, sm_89 plus PTX), and state the minimum driver in the catalog entry. Have the plugin preflight (`vox-plugin-nvml-probe` already exists) check driver version and compute capability and report a human-readable failure before loading the kernels.
- Write a manual smoke-test checklist for the user's machine: `nvidia-smi` output, `vox` plugin install, a real forward pass. Record driver, GPU and OS in the release notes as the verified tuple. Do not claim broader support.
**Detection:** Job log shows `exit code 100` from apt; `ldd libvox_plugin_mens_candle_cuda.so` shows `not found` lines on a clean container with only a driver.
**Phase:** P2 (build + ldd gate), P8 (user-machine smoke test).

### Pitfall 6: macOS builds sit at the 180-minute cap (arm64 included), Intel is over it
**What goes wrong:** `aarch64-apple-darwin` finished at 2h55m; `x86_64-apple-darwin` was cancelled at 3h00m (Fact 4). Adding signing, notarization, or any new crate pushes arm64 over the cap too. `macos-latest` is Apple Silicon, so the x86_64 leg is a cross-compile with no speedup. Fat LTO on a many-crate link is single-thread-bound.
**Why it happens:** `profile.dist` uses `lto = "fat"` across a workspace with a large dependency graph (Candle, jj-lib/gix, iroh, Tauri, wasmtime-class crates), built from scratch every run because tag runs cannot save caches (Pitfall 14).
**Consequences:** No macOS Intel artifact; a fragile arm64 one; releases that depend on a 3h job finishing.
**Prevention (pick in this order; the roadmap should test each cheaply):**
1. **Decide whether Intel macOS is in v0.6.0 at all.** Apple's last Intel macOS release is a past-or-imminent event, and GitHub's last Intel runner image (`macos-15-intel`) is retired in 2027 (see sources). Shipping Intel only for the `minimal` tier (`vox-langtool`, `voxup`) is a legitimate scope cut. State it on /download rather than silently omitting it.
2. Split the Intel leg into its own workflow with a per-job timeout under the cap, build fewer packages, and drop `heavy-retrieval` for Intel.
3. Change LTO for shipped CLI artifacts to `lto = "thin"` with `codegen-units = 16` and measure size and speed. Fat LTO is rarely worth 2+ hours. Do this on a branch with a timing comparison before deciding.
4. Reuse compiled dependencies: build the dependency layer once per toolchain/lockfile on `main` (the existing main-only cache policy allows this), restore it on tag runs.
5. Do not raise the cap. The milestone forbids it.
**Detection:** Job duration trending above 150 min; `x86_64-apple-darwin` cancelled.
**Phase:** P2.

### Pitfall 7: Apple Developer enrollment type is irreversible in practice, and it determines the signing identity forever
**What goes wrong:**
- **Organization** enrollment needs a legal entity, a D-U-N-S number (free, but it can take days to weeks to obtain or correct), a public website on a matching domain, and a person with legal authority. Apple verifies by phone or email. "Vox Foundation (in formation)" is not yet a legal entity, so this is likely blocked today.
- **Individual** enrollment is fast, but the Gatekeeper dialog and `codesign -dv` show the person's legal name as the publisher: `Developer ID Application: <Legal Name> (TEAMID)`.
- You cannot convert Individual to Organization. Switching means a new enrollment with a **new Team ID** and new certificates. (MEDIUM: from Apple's documented behavior.)
- Only the Account Holder can create Developer ID certificates.
**Why it matters here specifically:** vox uses the macOS Keychain (`keyring-store`). Keychain item access control and TCC grants are tied to the code-signing identity. A Team ID change makes every existing user get "vox wants to use your confidential information" prompts and lose prior grants. Plugin dylibs are checked against the host's Team ID (Pitfall 12).
**Consequences:** If the first public build is signed as an individual and later migrated to the foundation, every user hits keychain prompts and plugins signed with the old Team ID may fail to load.
**Prevention:**
- Decide before enrolling: either wait for the foundation to exist as a legal entity (then org, with the free nonprofit fee waiver if eligible), or enroll as an individual and plan for identity rotation.
- If individual, design for rotation now: sign plugins and host with `disable-library-validation` (Pitfall 12) so a later Team ID change does not brick plugins, store secrets with an access group or app-agnostic ACL if possible, and document the publisher name users will see.
- Create the Developer ID Application certificate on a machine you control, export the `.p12`, and keep an offline backup. Losing the private key means revoking and re-issuing.
- Isolate this as a user-only task with an explicit "waiting on user" status in the roadmap (the milestone already requires that).
**Detection:** D-U-N-S lookup returns no record; enrollment status stuck in "pending"; `security find-identity -v -p codesigning` shows no Developer ID Application identity.
**Phase:** P3 (start immediately: enrollment latency is the longest pole in the milestone, so kick it off first and run other phases while waiting).

### Pitfall 8: Notarization failures: hardened runtime, entitlements, nested code, and false verification
**What goes wrong:** Typical rejections: missing `--options runtime`, missing `--timestamp`, an unsigned or ad-hoc-signed nested binary, a `get-task-allow` entitlement left in, or sidecars signed with different flags than the app. The repo has no entitlements file today and bundles two `externalBin` sidecars (`vox`, `vox-ml-cli`).
Specific traps:
- **Stapling a CLI tarball is impossible.** Tickets can be stapled to `.app`, `.dmg` and `.pkg` only. A bare Mach-O or a `.tar.gz` can be notarized (the ticket is stored by Apple) but not stapled. First launch then needs network for Gatekeeper to look up the ticket. Do not write a CI step that tries to staple a tarball.
- **`spctl -a` on a bare CLI binary reports "rejected" even when it is correctly notarized**, because `spctl` assesses app bundles by default. The milestone's verification list (`spctl -a`, `xcrun stapler validate`) is valid for the `.dmg`/`.app` only. For CLI binaries use `codesign --verify --strict --verbose=2`, `codesign -dv --verbose=4` (look for `flags=0x10000(runtime)` and a `Timestamp`), and `xcrun notarytool log <id>` for the accepted status. A pkg wrapper, which can be stapled and checked with `spctl -a -t install`, is optional.
- **Downloaded via `curl` or voxup's `reqwest`, files get no quarantine attribute**, so Gatekeeper never assesses them. Notarization matters for browser downloads, the `.dmg`, and Homebrew casks. Do not claim the CLI install path "proved" notarization.
- **JIT/executable memory under hardened runtime:** any dependency that generates code at runtime (wasmtime-style engines, `mmap` with PROT_EXEC) needs `com.apple.security.cs.allow-jit`, and sometimes `allow-unsigned-executable-memory`, or the process is killed at startup with a code-signature error. The crate list includes `vox-plugin-runtime-wasm`. Test a signed build on a clean Mac, since an unsigned dev build will not reproduce it. (MEDIUM.)
- **Order of operations:** sign inside-out (dylibs and sidecars, then the app, then the dmg), notarize, staple the dmg, and only then compute checksums and the manifest. Checksumming first, or re-zipping after signing, produces a checksum that does not match the shipped file.
- **Tarball repack:** `tar` and `zip` can drop the signature of a binary only if the binary is modified. Archive creation is fine, but `strip`, `install_name_tool` or `lipo` after signing breaks it.
- First notarization for a new account can take hours rather than minutes. `notarytool submit --wait` inside a capped job will hang the job.
**Prevention:**
- Create `crates/vox-gui/entitlements.plist` with the minimum set (hardened runtime, plus `allow-jit` only if the JIT test proves it is needed, plus `disable-library-validation`, see Pitfall 12). Pass it to Tauri's `bundle.macOS.entitlements`.
- After the build, assert with `codesign -d --entitlements - --xml <path>` on **each** sidecar and the main binary that the intended entitlements were applied. Tauri signs externalBin sidecars but do not assume the entitlements propagate.
- Authenticate `notarytool` with an App Store Connect API key, not an Apple ID app-specific password. API keys do not expire with a password change and need no 2FA.
- Use a temporary keychain in CI and delete it in an `always()` step. Import the `.p12` with `-T /usr/bin/codesign` and set the key partition list.
- Split submit and poll into separate jobs (`notarytool submit` without `--wait`, then poll `notarytool info`) so a slow queue does not consume a 180-minute build job.
**Detection:** `notarytool log` JSON lists `The signature of the binary is invalid`, `The executable does not have the hardened runtime enabled`, or `The binary uses an SDK older than 10.9`; a signed build crashes with `Code Signature Invalid` on a clean Mac.
**Phase:** P3.

### Pitfall 9: Azure Trusted Signing (now "Artifact Signing") eligibility, and the 3-day certificate
**What goes wrong:**
- **Eligibility is narrow and has been tightening.** Microsoft's quickstart says individual developers for Public Trust must be located in the **United States or Canada**. Community-answered posts say organization Public Trust is available to organizations in the US, Canada, the EU and the UK. (HIGH for the individual rule per Microsoft's docs; MEDIUM for the org list, which is community-sourced.) An individual outside those regions cannot submit.
- A paid Azure subscription is required. For individual validation the billing account type must be "Individual" and match the validation type; if the billing details change, the validation must be recreated. The portal's "New identity" button is disabled without the **Artifact Signing Identity Verifier** role.
- Identity validation takes days, sometimes weeks, with back-and-forth documents. It cannot be done instantly "with the user in the browser" even though the account creation can.
- **Certificates live about 3 days and are rotated by the service.** A signature is only valid long-term if it carries a trusted **timestamp**. A `signtool sign` without `/tr http://timestamp.acs.microsoft.com /td SHA256 /fd SHA256` yields a binary that becomes "invalid" after the certificate expires. This is the number-one silent failure.
- The `signtool` plus `Azure.CodeSigning.Dlib` metadata JSON flow requires a recent SDK `signtool.exe` (10.0.2261.755 or later). The older one in `windows-latest` PATH may be picked first.
- SmartScreen: signing with a public-trust cert removes "Unknown publisher" but a brand-new publisher identity can still see reputation warnings for a while. Do not promise "no warnings". (MEDIUM.)
**Consequences:** Windows MSI and exe either unsigned or invalid within 3 days; winget validation and Defender flag unsigned installers more often (Pitfall 15).
**Prevention:**
- Settle the signing party and its country *first*. If the signer is an individual outside the US/Canada or an org outside US/CA/EU/UK, Azure is not available. Fallback to evaluate: SignPath Foundation (free for qualifying OSS projects) or an OV certificate from a CA. (MEDIUM: from memory, verify current terms.)
- Use OIDC federated credentials from GitHub Actions to Azure (no client secret), with the `Artifact Signing Certificate Profile Signer` role scoped to the one certificate profile. Restrict the federated credential to the release workflow on tag refs only.
- Make timestamping a hard gate: after signing, `signtool verify /pa /v` and `Get-AuthenticodeSignature` must show a `TimeStamperCertificate`; fail the job otherwise.
- Sign inner binaries first, then the MSI/installer, then compute checksums. For the Tauri bundle set a `bundle.windows.signCommand` (currently empty) so the NSIS/MSI and the inner exe are both signed.
- Record the subscription, region, account name and profile name in the release docs. The region choice cannot be changed later without recreating the account.
**Detection:** `signtool verify /pa` passes today and fails in a week (no timestamp); portal shows identity validation stuck "In progress".
**Phase:** P3 (start the account and validation immediately in parallel with Apple).

### Pitfall 10: crates.io is permanent, names are unreserved, and the first publish needs a token
**What goes wrong:**
- A published version can be yanked but never deleted or overwritten. A bad `0.6.0` of `vox-plugin-api` means `0.6.1` is the first usable version, and yanking does not remove it from `Cargo.lock` files that already resolved it.
- **Names are first-come.** `vox` belongs to another project (bearcove/vox). That project may own sibling names, so `vox-*` crates in the closure could already be taken. The milestone has verified only `vox-cli`, `voxup`, `vox-crypto` and `vox-plugin-sdk` as free. **Unverified:** `vox-plugin-api`, `vox-plugin-types`, `vox-bounded-fs`, `vox-mesh-types`, `vox-scaling-policy`, `vox-secrets`. Finding out mid-publish means renaming a crate that other workspace crates and `Plugin.toml` refer to.
- crates.io discourages placeholder squatting. The way to hold a name is to publish a real, working `0.x`. So "reserve early" means "publish the real crate early".
- **Trusted Publishing cannot create a new crate.** The first publish of each crate must use an API token (`CARGO_REGISTRY_TOKEN`, currently missing). OIDC trusted publishing can be configured only after the crate exists. (HIGH, per the Rust project's announcement.) The token must not be a long-lived broad token left in repo secrets afterward.
- **Rate limits:** new-crate publishes are throttled (a small burst, then roughly one per ten minutes). Nine new crates need retry-with-backoff in the publish job, not a tight loop. (MEDIUM: from memory.)
- Ownership defaults to the publishing person's GitHub account. That is a bus-factor and transfer problem for a foundation.
**Closure to publish (topological order):** `vox-crypto`, `vox-mesh-types`, `vox-plugin-types` first (leaves) -> `vox-scaling-policy` -> `vox-bounded-fs` -> `vox-secrets` -> `voxup`; and `vox-plugin-api` -> `vox-plugin-sdk`. That is 9 crates. Verify the order with `cargo metadata`, not by hand.
**Prevention:**
- Query all 9 names against `https://crates.io/api/v1/crates/<name>` today and record the result. If any is taken, rename in the workspace before anything is tagged.
- Run `cargo package --list -p <crate>` and check the `.crate` size (limit 10 MB) for each. Check that `README.md`, `LICENSE` and `description`, `license`, `repository` resolve (the workspace has `license = "Apache-2.0"`; confirm a `LICENSE` file is packaged, since a `license =` key alone is not a license file).
- `cargo publish --dry-run` **passes for leaf crates but fails for dependents** until their deps are on the registry, which makes the dry-run look broken. Do a real publish in order, with `--no-verify` off.
- Publish from a **clean checkout of the release tag**, never a dirty tree. Cargo refuses a dirty tree, and the temptation is `--allow-dirty`. Do not use it.
- After publishing, test in an empty directory with an empty `CARGO_HOME`: `cargo install voxup --locked`. This catches `include_str!`/`build.rs` paths that exist in the repo but not in the packaged crate. voxup's `profiles.v1.yaml` is crate-local, but it duplicates `contracts/distribution/profiles.v1.yaml`; add a parity test so the packaged copy cannot drift.
- Add an owner team after the first publish (`cargo owner --add github:vox-foundation:<team>`), and enable crates.io trusted publishing for later versions.
- Pin dependency version requirements in published manifests deliberately. `vox-*` deps are `version = "0.6.0"` with path, which resolves to `^0.6.0` for third parties. In a pre-1.0 series every `0.6.x` of a closure crate must stay compatible with the others.
**Detection:** `cargo publish` returns `crate name already exists` or `429`; `cargo install voxup` in a clean env fails to compile.
**Phase:** P4 (name check on day one).

### Pitfall 11: Plugin version coupling: a host patch release forces a full plugin rebuild, including the CUDA build
**What goes wrong:** AGENTS.md states that `[plugin] version` in a code plugin's `Plugin.toml` must equal the workspace version, and `load_code_plugin` refuses any other. The ABI range (12..=13) is therefore not what gates loading for release purposes. A `0.6.1` host refuses every `0.6.0` plugin on disk, so each patch release must rebuild and republish **all** plugin artifacts, including `mens-candle-cuda` and the metal builds. Those are slow jobs and today the CUDA one fails. A host-only hotfix then turns into a multi-hour, multi-platform release.
**Why it happens:** The version-equality check was written for a monorepo where host and plugins always ship together.
**Consequences:** Hotfix latency of hours; a temptation to skip plugin rebuilds and ship a host that rejects plugins already installed; voxup upgrade leaves the machine with a host and no loadable plugins.
**Prevention:**
- Decide the policy before v0.6.0: compatibility is by **ABI range plus a plugin API semver**, not by exact workspace version. If the check stays, then host and plugins release in lockstep and the pipeline must make a "rebuild everything" release cheap enough (cached, parallel, under the caps).
- voxup must resolve plugin artifacts by host version/ABI and refuse to upgrade the host without the matching plugin set, or upgrade plugins atomically with it.
- Add a CI matrix test: plugin artifacts from release N-1 loaded into host N, expecting load success inside the ABI range and a clear error outside it. This test is also the only way to catch an ABI bump that forgot to raise `VOX_PLUGIN_ABI_VERSION` (any trait or struct layout change; the `abi_stable` layout check will reject at load time but only once someone tries).
- Treat ABI changes as a release-gating review item. Third-party authors who build against `vox-plugin-sdk 0.6.0` from crates.io rely on the ABI staying stable across `0.6.x`.
- A plugin built against a different `rustc` or a different `abi_stable` version can fail layout checks. Pin the toolchain per ABI version (the repo already pins `rust-toolchain.toml`; record it in the plugin manifest).
**Detection:** Host log `plugin version mismatch` or `AbiInstability` after `voxup upgrade`; a catalog entry whose plugin zip is older than the host asset.
**Phase:** P5. Decide the policy early because it shapes P2 (CI cost) and P8.

### Pitfall 12: macOS library validation rejects plugin dylibs signed by any other team (or ad-hoc signed)
**What goes wrong:** The signed, hardened-runtime host `vox` `dlopen`s plugin `.dylib`s that voxup downloaded later. With library validation (the default under hardened runtime), a dylib must be signed by the same Team ID as the host or be Apple-signed. An ad-hoc-signed dylib, which is what the Rust linker produces by default on Apple Silicon, or one signed by a different Team ID, fails with `code signature ... not valid for use in process: library load disallowed by system policy`. It passes in dev because dev builds are unsigned and non-hardened.
**Consequences:** Every ML plugin fails to load on macOS release builds, even though CI smoke tests passed on unsigned artifacts. It also makes a future Team ID change a breaking event (Pitfall 7).
**Prevention:**
- Sign every shipped `.dylib` with the release identity, hardened runtime, and timestamp, in the same signing job as the host. Notarize the plugin zips (as submitted `.zip` they cannot be stapled; the ticket lives with Apple).
- Decide whether the host carries `com.apple.security.cs.disable-library-validation`. Given that plugin integrity is already enforced at the application layer (checksums and the `vox-crypto` signing contract), enabling it is a defensible tradeoff and decouples plugin signing from the host's Team ID. Record the decision in an ADR.
- Test on a clean Mac: install the **released** artifacts through voxup (not a local build), run the plugin, and read `log show --last 5m --predicate 'process == "vox"'` for rejections.
**Detection:** `dlopen` error text mentioning `code signature`, `Team ID`, or `library load disallowed`.
**Phase:** P3 and P5.

### Pitfall 13: ghcr.io images are private on first push, and `latest` can move to a prerelease
**What goes wrong:**
- A package first created by a workflow is **private**, so `docker pull ghcr.io/vox-foundation/vox` returns `denied` for anonymous users. Changing visibility to public is a settings-UI action, and the REST API does not offer a way to flip it. (MEDIUM: from memory and the API reference's absence of such an endpoint; the search did not confirm it.) The org must also permit members to change package visibility.
- A package is only linked to the repo (and inherits its README/permissions) if the image carries `org.opencontainers.image.source=https://github.com/vox-foundation/vox`.
- Tagging `latest` unconditionally means an `rc` push moves `latest` to a prerelease.
- Multi-arch via QEMU emulation of arm64 on an x86 runner is very slow with a Rust workload; building twice natively (hosted arm64 runners exist for public repos) is the right approach.
- `vox-cli` default features include `keyring-store` and `gui`, which pull dbus/glib/GTK. An image built with defaults is large and may need runtime libs that the base image lacks.
**Prevention:**
- Make "set package public" an explicit user-only step with the exact click path in the roadmap, done once before the first public tag. It persists across later pushes.
- The proof is an anonymous pull from a clean environment: `docker logout ghcr.io; docker pull ghcr.io/vox-foundation/vox:0.6.0` plus `docker run ... vox --version`.
- Use `docker/metadata-action` with `latest` enabled only for stable semver tags; `0.6.0-rc.N` gets only its own tag.
- Build the image from `--no-default-features` plus the headless feature set, on a baseline-glibc base (Pitfall 4), and say in the docs that it is the CLI/server image, not the GUI.
**Detection:** `docker pull` from a logged-out shell returns `unauthorized`; the package page shows no linked repository.
**Phase:** P6 (user-only visibility step), P8 (anonymous pull proof).

---

## Moderate Pitfalls

### Pitfall 14: Release builds blow the 10 GB cache budget or never hit it
**What goes wrong:**
- Tag-triggered runs run in the tag's ref scope. The repo's cache rule is "save only from `main`" (correct). Consequently a release run can restore only caches that `main` saved with a matching key, and nothing in CI's existing keys corresponds to the `dist` profile with `lto = "fat"`. Every release build is a cold build, which is why macOS takes ~3h.
- The opposite mistake is also tempting: add a `main`-side job that caches the `dist` profile for 6 targets. One workspace `target/` for a dist build can be several GB. Six of them exceed the 10 GB LRU budget and evict the caches every PR job depends on, which slows CI for days.
- `Jimver/cuda-toolkit` can save its own toolkit cache by default. Left on, it writes ~GB-sized entries scoped to the tag ref, i.e. write-only garbage per the repo's own policy. (MEDIUM: verify the input name `use-github-cache` against the pinned action version.)
- `actions/upload-artifact` for intermediate build outputs counts against storage quota (separate from the cache) and defaults to 90 days retention.
**Prevention:**
- Cache **dependencies only** (not workspace crates) for the dist profile, key it on `Cargo.lock` plus toolchain plus target, and save it from a scheduled `main` job for only the slowest legs. Measure the size first with `gh api repos/vox-foundation/vox/actions/cache/usage` and `gh cache list --sort size_in_bytes`.
- Disable the CUDA action's cache, and delete the toolkit from the runner afterward if disk is tight.
- Set `retention-days: 1` to `3` on intermediate artifacts; keep release assets on the Release itself.
- Enforce with the existing `vox ci cache-key-lint`, and add a budget check to the release-prepare workflow that fails when cache usage exceeds, say, 7 GB.
**Detection:** `gh cache list` shows many entries with ref `refs/tags/...` or `refs/pull/...`; PR CI cold-start times jump after a release attempt.
**Phase:** P2.

### Pitfall 15: Homebrew, Scoop and winget each have a review or format rule that fails after publish, not before
**What goes wrong and prevention:**
- **Homebrew tap:** repo must be named `homebrew-<name>` (for example `vox-foundation/homebrew-tap`) to be tappable as `brew install vox-foundation/tap/vox`. Formula URLs must point to **published** release assets; a draft's URL is 404 for the tap and for `brew audit --online`. Provide per-arch `sha256` for `on_arm` and `on_intel`. Run `brew audit --strict --online --new` and `brew test` in the tap's CI. Auto-bumping needs a PAT with write access to the tap repo (a user-only secret). homebrew-core is out of scope: it requires notability thresholds and builds from source. Also be aware Homebrew has been phasing out casks that fail Gatekeeper, and macOS 15+ makes overriding a quarantined unsigned app a Settings-based manual step. A cask of the GUI without notarization is a broken install for most users. (MEDIUM: Homebrew policy from memory.)
- **Scoop:** begin with your own bucket (`scoop-vox`) with `checkver` and `autoupdate`; `scoop-extras` has notability/acceptance criteria and its own review. Hashes must be computed from the **published** asset. Zip layout and `bin` paths must match what the zip contains.
- **winget:** PRs go to `microsoft/winget-pkgs`. Automated validation downloads the installer from `InstallerUrl` and tests install/uninstall in a VM, and a moderator reviews accepted submissions. The URL must be a stable, versioned, publicly downloadable asset URL (never `latest`, never a draft). Hash mismatch, a blocked download, or Defender flagging an unsigned installer fails validation. The `PackageIdentifier` (for example `VoxFoundation.Vox`) is permanent. An MSI's `UpgradeCode` must stay constant across versions or each release creates a second Add/Remove entry; the existing `vox-cli-0.6.0-x86_64.msi` should be checked. Release-automation actions for winget need a PAT, a fork of winget-pkgs, and generally the package must already exist, so the **first version is a manual `wingetcreate new` submission** by the user. Allow days to weeks for the first merge; plan P6 and P8 so they are not blocked on it.
- All three need the manifest to be generated from `release-manifest.json` (Pitfall 3), run only after the release is published, and must fail loudly if the asset is missing.
**Detection:** `brew audit` errors on URL/sha; winget PR bot comments `Validation-Installation-Error` or `Manifest-Validation-Error`; Scoop `checkver` reports hash mismatch.
**Phase:** P6.

### Pitfall 16: voxlang.org docs drift, and `/download` reading the GitHub API directly
**What goes wrong:**
- Hardcoded version strings in install snippets and docs. The milestone already requires generating them from the manifest; the trap is generating them at **docs build time from `main`** (which says `0.7.0-dev`) instead of from the published release.
- The /download page calling `api.github.com` from the browser hits the unauthenticated rate limit (60 requests per hour per IP), which is shared behind corporate NATs, and returns `403` for the page's users. Draft releases are invisible to it, which is correct, but a prerelease also appears in the list unless filtered.
- "Release published triggers deploy" using `GITHUB_TOKEN` events does not trigger other workflows; the deploy workflow must be triggered by `workflow_run`, `repository_dispatch` with a PAT, or merged into the release workflow's last job. Cross-repo (`voxlang.org` is a separate repo) needs a PAT or GitHub App.
- A versioned-docs scheme multiplies pages (the site already has ~930+). Each version could multiply the Pagefind index, the sitemap and the link check, and a `since`/`until` frontmatter approach is cheaper than full per-version builds.
- The drift gate that compares docs to the *released binary* can itself drift: run it against the published artifact (download, run `--help`/`vox ci` introspection) not against `target/debug`.
**Prevention:**
- Build `/download` from a **static `releases.json` generated at deploy time** from the manifest (stable, cached, no client-side rate limit). Optionally refresh client-side with a fallback to the static file.
- Filter out `prerelease` and `draft` from the default list; show rc builds only behind an explicit toggle.
- Let docs state "latest stable" via the manifest and use `since:` frontmatter for feature gating. Do not build separate site copies per version unless a real breaking change forces it.
- Make the release workflow end with a `repository_dispatch` to the site deploy and require a green site deploy as part of the "published" definition of done.
**Detection:** Page shows `0.7.0-dev` or a stale version; a browser console `403 rate limit exceeded`; docs deploy not triggered after publish.
**Phase:** P7.

### Pitfall 17: Package signing order breaks checksums, SBOM and the manifest
**What goes wrong:** Checksums, the manifest, winget/brew/scoop hashes and `install.sh` verification all depend on the *final* bytes. Windows signing, macOS signing and notarization alter the file. Any pipeline that computes `checksums.txt` in the build job, before the signing job, publishes hashes of unsigned files.
**Prevention:** One order, documented and enforced by job `needs:` edges: build -> sign (inside-out) -> notarize -> staple -> package -> checksum/manifest -> upload -> verify anonymously -> publish. No job after the manifest step may modify an artifact. Add a final job that re-downloads every asset anonymously and re-hashes it against the manifest.
**Phase:** P1 (design), P3 (implementation).

### Pitfall 18: `install.sh` / `install.ps1` and voxup fetch semantics
**What goes wrong:** The scripts resolve "latest" and verify only `checksums.txt` from the same release. A compromised release replaces both file and hash, so this gives integrity against corruption but not against tampering. A script piped to `sh` that errors midway can leave a partial install; a script that selects assets by guessing platform strings will break when asset naming changes (Pitfall 3).
**Prevention:** Fetch assets by the manifest's `target` key; verify a detached signature on the manifest (ed25519 via `vox-crypto` is already the repo's primitive) where the public key is embedded in the script and voxup; install to a temp dir and move atomically; honor `VOX_VERSION=` pinning; never silently fall back from "verification failed" to "install anyway".
**Phase:** P1/P8.

---

## Versioning, Nightly Channel and Dev-Build Pitfalls (scope items 10-13)

Added after the coordinator's second scope message. Verified repo facts:
- `vox-build-meta` returns the string `"dev"` for the build number in a shallow clone (it no longer returns `1`). A shallow release build now says `0.6.0+build.dev` unless `VOX_BUILD_NUMBER` is set.
- `nightly-artifacts.yml` creates `--draft --prerelease` releases on ref `nightly-YYYYMMDD`. `retention-days: 7` applies to build artifacts only, and nothing prunes the releases.
- `voxup` (`channel.rs`) looks up an asset literally named `checksums.txt`.
- The gpu-plugin-metal, gpu-plugin-cuda and oratio-plugin jobs and the SPDX SBOM step in `release-binaries.yml` are all `continue-on-error: true`.

### Pitfall 23: Workspace version frozen at `0.6.0` makes dev, nightly and release indistinguishable
**What goes wrong:** `CARGO_PKG_VERSION` has been `0.6.0` on every commit since May, so the semver part of `--version` is identical for a nightly, a branch build and the real release. The only discriminator is `+build.N (GITHASH)`. Build metadata is **ignored by semver precedence** (`0.6.0+build.9` equals `0.6.0+build.10`), so `vox upgrade`, voxup, the plugin loader, crates.io and winget cannot order them. Dev builds also satisfy `^0.6.0` and `>= 0.6.0`, so a dev build looks "at least as new as" the release.
**Consequences:** After v0.6.0 ships, a nightly (still `0.6.0+build.N`) has the same version as stable. `voxup upgrade` says "up to date" or downgrades. The published `vox-crypto 0.6.0` on crates.io is not the same bytes as the `0.6.0` in a nightly's tree, which breaks "what source built this" reasoning.
**Prevention:**
- Bump the workspace to `0.7.0-dev` in the commit right after `v0.6.0` is cut (enforced by `release-prepare`). Between releases the workspace version is always `<next>-dev`.
- Add a CI guard: a plain `X.Y.Z` workspace version is allowed only on a commit tagged (or about to be tagged) `vX.Y.Z`.
- Nightlies get a computed version injected at build time (env override), not a committed one.
**Detection:** `vox --version` on a nightly and on the stable release show the same `X.Y.Z` prefix.
**Phase:** P1 (decide before the rc rehearsal so the rc is built under the final scheme).

### Pitfall 24: Semver prerelease ordering: where `-nightly` sorts relative to `-rc`, `-dev` and the release
**What goes wrong:** Semver rules: prerelease identifiers compare left to right; numeric identifiers compare numerically; alphanumeric ones compare lexically in ASCII; a numeric identifier sorts below an alphanumeric one; any prerelease sorts below its release.
- `0.7.0-dev` < `0.7.0-nightly.20261211` < `0.7.0-rc.1` < `0.7.0`. That is the wanted order, but it holds only because "dev" < "nightly" < "rc" lexically. Rename any of them (`alpha`, `beta`, `canary`) and the order changes: `-nightly` sorts after `-alpha` and before `-rc`, but also *before* `-snapshot`.
- `0.7.0-nightly.20261211` (numeric second identifier) orders by date. Today's ref style `nightly-20261211`, or `nightly.2026-12-11`, is one alphanumeric identifier compared lexically, so it still sorts but mixes with other strings.
- Nightly dates are not monotonic with commits: a re-run or backfill gets a lower number than a later-day build of an earlier commit.
- Tools disagree. The Rust `semver` crate and crates.io follow semver. winget uses its own comparer that does **not** implement semver prerelease precedence (a prerelease can sort above the release). Debian needs `~` for prerelease. WiX/MSI is numeric only (Pitfall 25). (MEDIUM for winget and dpkg specifics; verify with a test.)
**Prevention:**
- One doc and one function define the scheme: stable `X.Y.Z`; rc `X.Y.Z-rc.N`; nightly `X.Y.Z-nightly.YYYYMMDD`; dev `X.Y.Z-dev`. Put the comparison in a small published crate (voxup or a types crate). Unit test: `dev < nightly < rc < release`.
- voxup resolves "latest nightly" by the date identifier, not by semver max. "Latest stable" ignores every prerelease.
- Package managers get only stable. Nightlies go only through voxup and GitHub prereleases.
**Detection:** The ordering unit test is missing or fails; `dpkg --compare-versions 0.7.0-nightly gt 0.7.0` is true.
**Phase:** P1.

### Pitfall 25: MSI/WiX and Tauri reject semver prerelease and build metadata
**What goes wrong:** MSI `ProductVersion` is `major.minor.build[.revision]`, numeric only, with major and minor limited to 0-255 and build to 65535 (MEDIUM: from Windows Installer docs, from memory). `0.7.0-nightly.20261211` is invalid, and a date like `20261211` overflows the build field. Windows Installer ignores the fourth field when detecting major upgrades, so two nightlies mapped to `0.7.0.N` may not replace each other. Tauri's bundler rejects non-numeric prerelease strings for WiX and drops `+build` metadata.
**Consequences:** Nightly and rc Windows bundles fail in the bundler (check the log of the open `GUI Cross-Platform Build` nightly-failure issue #731 as a candidate), or install side by side without upgrading, and `UpgradeCode`/`ProductCode` churn leaves duplicate Add/Remove Programs entries (also a winget problem, Pitfall 15).
**Prevention:**
- Define an explicit, monotonic mapping from the canonical version to an MSI-safe three-field version. Example: stable `X.Y.Z` stays `X.Y.Z`; nightly and rc map into a reserved build range, with the date encoded as days-since-a-fixed-epoch (fits 16 bits for decades). It must preserve the Pitfall 24 order and live in one tested function.
- Decide one `UpgradeCode` for all channels, or a separate one per channel (nightly installs side by side with stable). Then test install, upgrade, uninstall on a clean VM.
- Generate `tauri.conf.json` `version` from the canonical version at build time; never hand-edit. macOS `CFBundleVersion` has its own numeric-dotted rule.
- `.deb`: use `~` for prerelease (`0.7.0~nightly.20261211`) so it sorts before the release in dpkg.
**Detection:** Bundler error mentioning `invalid version` or `pre-release identifier`.
**Phase:** P1 (mapping function), P2 (bundler legs), P8 (clean-VM upgrade test).

### Pitfall 26: Build numbers: shallow clones, the `"dev"` string, and cross-job disagreement
**What goes wrong:**
- `rev-list --count HEAD` in a depth-1 checkout returns 1. `vox-build-meta` now detects this and emits `dev`. That fixes the lie, but any workflow that omits `fetch-depth: 0` and `VOX_BUILD_NUMBER` ships `0.6.0+build.dev`. The `release-binaries.yml` build matrix uses `fetch-depth: 0`. The GPU plugin jobs in the failed run used a plain checkout, and `release-installers.yml`, `release-gui.yml` and `nightly-artifacts.yml` were not checked.
- Commit count is not monotonic across branches or after history rewrites (the repo already had a history scrub). Two builds of different branches can share a number.
- The CLI, plugins, GUI bundle and manifest are built in separate jobs. If each computes its own number, one release carries several `+build.N` values, and any host-vs-plugin check that includes the build number fails.
- `dev` is not numeric. Code that parses the build number as an integer (MSI mapping, nightly sorting, voxup) panics or sorts lexically.
**Prevention:** One early job computes the tuple (`version`, `channel`, `git_sha`, `build_number`) once and exports it as a job output and into the release manifest. Every other job receives it through `VOX_BUILD_NUMBER`/env and never recomputes. For releases the build number is informational; the version is the identity. Treat `dev` as a valid "unknown" in every parser. Add a release gate that fails if any shipped artifact's `--version` contains `build.dev` or `build.1`.
**Detection:** `vox --version` in a release artifact shows `+build.dev` or `+build.1`; one release shows two different build numbers.
**Phase:** P1.

### Pitfall 27: Plugin exact-version equality refuses dev and nightly builds
**What goes wrong:** `load_code_plugin` requires `[plugin] version` to equal the workspace version (Pitfall 11). With a `0.7.0-dev` workspace, any plugin built at a different dev commit or from the release line fails to load. A contributor who rebuilds only the host after `git pull` gets a host that rejects every plugin in `~/.vox/plugins`. Nightly plugin zips use `retention-days: 7` as artifacts, so the plugin matching an old nightly host may be gone. The usual escape is "disable the check", and that then ships.
**Prevention:**
- Compatibility key for plugins is the ABI range plus the `vox-plugin-api` semver, not the workspace version. Keep version equality as a **warning** for dev builds and enforced for stable.
- If strict equality stays, the nightly channel must publish plugin zips with the same version string and the same retention as the host asset, and voxup installs host and plugins as one atomic set.
- Compare only the `X.Y.Z-dev` core in the loader, ignoring build metadata.
- CI test: host at commit A with plugin at commit B inside the same ABI loads; bump the ABI and expect a clear refusal naming both ABI numbers.
**Detection:** `plugin version mismatch` after `git pull && cargo build -p vox-cli`; nightly host asset present, plugin asset expired.
**Phase:** P5.

### Pitfall 28: Nightly release sprawl and retention
**What goes wrong:** A daily cron makes one release per day. The repo already has several draft `nightly-*` releases. That is 365 releases and tags per year. The Releases API paginates at 30 by default, so any consumer that does not paginate sees only the newest. Release tags remain after a release is deleted, which degrades `git tag`, `git describe` and git-cliff. `retention-days: 7` affects workflow artifacts only. A nightly published as a non-draft prerelease is visible anonymously and to any consumer that lists `/releases` without filtering, including a naive "latest" in `install.sh`.
**Prevention:**
- Prefer **one rolling `nightly` release** with replaced assets, plus at most a short dated archive (keep the last 7 to 14), or prune dated releases on a schedule with `gh release delete --cleanup-tag`.
- The pruner is a separate guarded workflow (the existing nightly workflow header forbids deleting releases). It matches only `^nightly-[0-9]{8}$`, never touches `v*`, supports dry-run, and logs what it deletes.
- If immutable releases are enabled (Pitfall 3), a rolling release cannot be updated. Check the setting first. Nightlies may need an exemption or a different mechanism.
- voxup resolves channels from a small `channels.json` or `releases/tags/nightly`, not by listing all releases.
- Nightlies are never pushed to Homebrew, Scoop, winget, ghcr `latest` or crates.io.
**Detection:** `gh release list --limit 200 | wc -l` grows daily; the /download page lists nightlies by default.
**Phase:** P1 (retention design), P7 (page filtering).

### Pitfall 29: voxlang.org deploying from an unpublished or draft release
**What goes wrong:**
- Drafts are invisible to anonymous API calls. A deploy triggered by the workflow that creates the draft builds a /download page with no assets or the previous version, or works in CI with an authenticated call and 404s for users.
- `release: published` fires for prereleases too. A deploy on every published prerelease makes an rc "latest" unless the generator filters `prerelease == false`.
- A release published with `GITHUB_TOKEN` does not trigger other workflows, so the deploy silently never runs. A PAT or GitHub App token does.
- The site lives in a separate repo (`voxlang.org`). A cross-repo trigger needs `repository_dispatch` with a PAT or app and is easy to leave unwired, so the "no manual step" requirement breaks with no red job.
- Deploying before assets are verifiable (Pitfall 3) advertises links that 404 for minutes, or permanently if the publish gate then fails.
**Prevention:** Make the site deploy the **last** job of the publish workflow, dependent on the anonymous-download verification job. It reads `releases.json` generated from that release's manifest, filters `draft` and `prerelease`, and fails red rather than falling back to the previous version. Test: a draft, an rc and a nightly each leave the site unchanged. The dispatch token is a user-only secret, so confirm it exists before P7 starts.
**Detection:** /download shows a version that `gh release view --json isDraft` says is a draft; the site build log shows `0 assets`; no site deploy run follows a publish.
**Phase:** P7 (dispatch secret is a user-only item).

### Pitfall 30: Docs version drift
**What goes wrong:**
- Docs are built from `main` (`0.7.0-dev` after the bump) and describe features absent from the latest stable binary. Readers copy a flag stable `0.6.0` lacks. This is the permanent state between releases unless pages carry `since`/`until`.
- Install snippets generated at build time show the version that existed when the site last deployed, so they lag until the next deploy.
- The current drift gate and its nightly (`Docs Drift Refresh`, #747) compare docs to `main`, not to the published binary, so it stays green while docs describe `main`-only commands. The new requirement is a gate against the **released** binary: download the published artifact and compare its command catalog. This is a separate job from `ssot-drift`.
- Generated references (`cli-command-surface.generated.md`, `mcp-tools.generated.md`) describe `main`. Published as "the reference", they document unreleased commands.
- Per-version site copies multiply a ~930-page site (build time, link check, Pagefind index, sitemap) and multiply stale copies nobody updates. A wrong "latest vs older" banner is worse than none.
**Prevention:**
- One docs tree with `since:`/`until:` frontmatter, a build-time filter and a banner such as "documents `0.7.0-dev`; latest stable is `0.6.0`". Snapshot only when a breaking change forces it.
- Stable-view references are generated from the released binary; the "next" view from `main`, labeled.
- Run the released-binary drift gate on the **rc** so drift blocks the stable tag.
- Never hardcode a version in `.md`/`.mdx`. Add a lint that fails on a literal version string outside changelog or `since:` fields.
**Detection:** A page documents a command absent from the stable binary's `--help`; the version badge differs from the install snippet.
**Phase:** P7.

### Pitfall 31: Silent partial releases from `continue-on-error`, and a non-blocking SBOM
**What goes wrong:**
- `gpu-plugin-metal`, `gpu-plugin-cuda` and `oratio-plugin` are `continue-on-error: true` and are listed in the `publish` job's `needs`. A failed job under `continue-on-error` counts as success for `needs`, so a release can be assembled **without** the CUDA or Metal plugin and nothing turns red. The v9.8 run avoided this only because the cancelled Intel build skipped publish. The catalog advertises these plugins, so voxup would 404 on install.
- The SBOM step (`anchore/sbom-action`, SPDX) is `continue-on-error: true`. If it fails, the release ships without an SBOM and without a signal. The commented-out CycloneDX block above it is only a stub, so SPDX is the only SBOM.
- The SBOM scans only `release-artifacts/` (the files), not the Rust dependency graph, so it is weaker than it looks.
**Prevention:**
- Replace `continue-on-error` with a **manifest gate**: publish fails unless every non-optional asset in `release-manifest.json` exists. Optional plugins are marked optional and are then removed from that release's generated catalog entry.
- The SBOM is hard-required for stable tags and best-effort for rc and nightly. Verify it is attached in the anonymous-download proof. For dependency-level detail use `cargo cyclonedx` or `cargo auditable`, and put the SBOM hash in the manifest.
**Detection:** A release lacks `sbom.spdx.json`; the run summary shows a red job under a green workflow; the catalog lists a plugin zip absent from the release.
**Phase:** P1 (gate), P2 (plugin jobs), P8 (verification).

### Pitfall 32: Checksum filename contract: voxup, `install.sh` and producers disagree
**What goes wrong:** Confirmed: `voxup` (`channel.rs` `find_asset("checksums.txt")`, `download.rs::parse_checksums`) and `scripts/install.sh` both require `checksums.txt`. `release-binaries.yml` writes it. `release-installers.yml` writes `checksum.txt`, and the draft v9.8 contains only `checksum.txt`. `release-gui.yml` writes `axis-checksums.txt`. Depending on which job's assets exist, voxup and install.sh fail closed ("refusing to install unverified"). The risk is someone loosening the lookup so it fails open. No single file covers the whole release.
**Prevention:** One merged `checksums.txt` produced by one final job from the manifest, covering every asset including GUI and plugin zips, with a signature over it (Pitfall 18). Retire `checksum.txt` and `axis-checksums.txt` as release assets. Add a voxup test that parses the real checksums file from the rc, and a CI check that `checksums.txt` lists every manifest asset. Keep voxup's lookup strict.
**Detection:** `gh release view <tag> --json assets --jq '.assets[].name'` shows `checksum.txt` and no `checksums.txt`.
**Phase:** P1.

---

## Minor Pitfalls

### Pitfall 19: Cargo.toml `include`/`exclude` and packaging size
**What goes wrong:** The 10 MB crate limit and unintended files (test fixtures, `.vox` corpora, large `tests/` data) in the `.crate`. The workspace root `exclude` list is a workspace setting and does not affect packaging.
**Prevention:** Set `[package] include = [...]` explicitly for the 9 crates; check `cargo package --list` output and size in CI as a pre-publish gate.
**Phase:** P4.

### Pitfall 20: Release notes, changelog and version display
**What goes wrong:** git-cliff over a history with 2-component `v*` tags and 528+ `fix()` commits produces a huge or wrong first changelog; `vox --version` shows `+build.N (GITHASH)` and `vox upgrade` compares semver, so build metadata must be stripped or compared correctly.
**Prevention:** First-release notes are hand-written; git-cliff is scoped with `--tag-pattern`; add a test that `vox upgrade` treats `0.6.0+build.9` as equal to `0.6.0`.
**Phase:** P1, P7.

### Pitfall 21: Windows MSI/NSIS specifics
**What goes wrong:** MSI built per-user vs per-machine, PATH update without a reboot, and `vox.exe` versus `vox-gui.exe` naming collisions across the CLI MSI and the Tauri bundle.
**Prevention:** One component GUID/UpgradeCode set per product, tested install -> upgrade -> uninstall on a clean VM in the live-proof phase.
**Phase:** P3, P8.

### Pitfall 22: "Paper code" verification, the non-negotiable
**What goes wrong:** Verification run from a developer machine with cached credentials, a populated `CARGO_HOME`, existing `~/.vox/plugins`, or a logged-in `gh`/docker succeeds when a stranger's machine would not.
**Prevention:** The live-proof phase runs on **fresh runners and fresh containers/VMs with no secrets**, and a clean `HOME`: `cargo install voxup --locked`; `curl | sh`; `brew install`; `scoop install`; `winget install`; `docker pull`; each followed by `vox --version`, plus a plugin install and load. The user's NVIDIA box and (if possible) a clean Mac and Windows machine cover what hosted runners cannot.
**Phase:** P8.

---

## Phase-Specific Warnings

| Phase | Topic | Likely pitfall | Mitigation |
|-------|-------|----------------|------------|
| P1 | Tag namespace | `v*` triggers still fire; stale `v0.6.0` tag (Pitfalls 1, 2) | Delete stale tags, strict tag regex gate, milestone tags to `milestone-vX.Y` |
| P1 | Release object | Three writers, three checksum names, draft race (Pitfall 3) | Single release owner, manifest-driven, one `checksums.txt` |
| P2 | Linux builds | glibc 2.43 baseline from `ubuntu-latest` (Pitfall 4) | Pin runner or zigbuild; ELF `GLIBC_` ceiling gate |
| P2 | CUDA | apt exit 100 on 26.04; runtime arch/driver/toolkit mismatch (Pitfall 5) | CUDA devel container, `ldd` gate, arch list, driver preflight |
| P2 | macOS | arm64 at 2h55m, Intel over cap (Pitfall 6) | Scope cut for Intel, thin LTO measurement, split job |
| P2 | Cache | Cold dist builds vs 10 GB budget (Pitfall 14) | Deps-only main-saved cache, no tag-scope saves, short artifact retention |
| P3 | Apple enrollment | Org needs a legal entity and D-U-N-S; individual means Team ID change later (Pitfall 7) | Decide entity first, design for identity rotation, start enrollment day one |
| P3 | Notarization | CLI cannot be stapled; `spctl` false negative; entitlements (Pitfall 8) | Verify with `codesign`/`notarytool log`; staple dmg only; entitlements file |
| P3 | Windows signing | Eligibility, 3-day cert, missing timestamp (Pitfall 9) | Check region first, timestamp gate, OIDC, `signCommand` |
| P3/P5 | Plugin dylibs | Library validation on macOS (Pitfall 12) | Sign all dylibs, ADR on `disable-library-validation` |
| P4 | crates.io | Unverified names, first-publish token, rate limit, permanence (Pitfall 10) | Name check now, real ordered publish, clean-env `cargo install` proof |
| P5 | Plugin versions | Exact-version coupling forces full rebuild (Pitfall 11) | Policy decision, N-1 plugin load test, atomic voxup upgrade |
| P6 | Channels | Draft URLs, first winget PR manual, ghcr private (Pitfalls 13, 15) | Manifest-driven generators, user-only steps listed explicitly |
| P7 | Site | Version from `main`, GitHub API rate limit, no deploy trigger (Pitfall 16) | Static `releases.json`, dispatch from release workflow |
| P0 | Red nightlies | Releasing on a red base hides new failures among old ones | Verify green nightlies first; close issues #750, #747, #737, #732, #731, #585, #583 |
| P1 | Versioning | Frozen `0.6.0`, prerelease ordering, MSI numeric limits, `build.dev` (Pitfalls 23-26) | `0.7.0-dev` bump, one version function, MSI mapping, single build-number job |
| P1/P2 | Gates | `continue-on-error` plugin jobs and SBOM ship partial releases (Pitfall 31) | Manifest gate, hard SBOM for stable |
| P5 | Dev plugins | Exact-version equality rejects dev builds (Pitfall 27) | ABI-range compatibility, warning-only for dev |
| P1/P7 | Nightly channel | Release sprawl, nightlies leaking to package managers or the site (Pitfalls 28, 29) | Rolling nightly release, guarded pruner, site filters prerelease/draft |
| P7 | Docs | Drift against `main` instead of the released binary (Pitfall 30) | `since:` frontmatter, released-binary drift gate on the rc |
| P8 | Proof | Verification on a dev machine (Pitfall 22) | Clean-room installs, anonymous downloads, rc rehearsal first |

## Suggested ordering implications for the roadmap

1. **Start the long-lead user-only items on day one, in parallel:** Apple enrollment, Azure identity validation, the crates.io name check and token, the winget first submission, the ghcr visibility step. Their latency is days to weeks, and nothing in code can speed them up.
2. **P1 before everything else**, since every rehearsal tag is exposed to the `v*` trigger until it lands.
3. **Decide three policies before building:** the signing identity and entity (Pitfall 7), the plugin version-compat policy (Pitfall 11), and whether Intel macOS ships (Pitfall 6). Each decision changes the shape of later phases.
4. **Land the versioning scheme (Pitfalls 23-26) with P1 before the first rc.** The rc must already be built under the final scheme, otherwise the rehearsal proves nothing about the stable tag.
5. **Always rehearse with a prerelease `v0.6.0-rc.N`** end to end (anonymous download, install, plugin load) before the stable tag. Publishing the stable tag is the single irreversible step across crates.io, immutable releases and package-manager manifests.

## Sources

- Repo verification (HIGH): `.github/workflows/release-binaries.yml`, `version-tag-guard.yml`, `release-installers.yml`, `release-gui.yml`, `.github/actions/setup-rust/action.yml`, `scripts/install.sh`, `crates/vox-plugin-api/src/lib.rs`, `crates/voxup/Cargo.toml`, root `Cargo.toml` (`[workspace.dependencies]`, `[profile.dist]`), `crates/vox-gui/tauri.conf.json`; `git ls-remote --tags origin 'v0.*'`; `gh release list`; `gh run view 47246199184` job timings and `--log-failed` (runner image `ubuntu-26.04`, `apt-get -y install cuda-12-4` exit 100, arm64 macOS 01:47 to 04:42, x86_64 macOS 01:52 to 04:52 cancelled).
- [Azure Artifact Signing quickstart (individual Public Trust limited to US/Canada)](https://learn.microsoft.com/azure/artifact-signing/quickstart): MEDIUM-HIGH (page title and summary seen via search; re-read before enrolling).
- [Azure Artifact Signing FAQ](https://learn.microsoft.com/azure/artifact-signing/faq) and [Artifact Signing resources and roles](https://learn.microsoft.com/en-us/azure/artifact-signing/concept-resources-roles): MEDIUM (identity verifier role, billing-account matching).
- [Microsoft Q&A: Azure Trusted Signing can't create an Individual identity validation](https://learn.microsoft.com/answers/a/2028104): LOW-MEDIUM (community answer for the org region list).
- [GitHub changelog: macOS 13 runner image closing down](https://github.blog/changelog/2025-09-19-github-actions-macos-13-runner-image-is-closing-down/) and [upcoming macos-latest migration changes](https://github.blog/changelog/2025-07-11-upcoming-changes-to-macos-hosted-runners-macos-latest-migration-and-xcode-support-policy-updates/): MEDIUM (`macos-15-intel` is the last x86_64 hosted image, retired 2027).
- [crates.io development update, July 2025 (trusted publishing; first release must be manual)](https://blog.rust-lang.org/2025/07/11/crates-io-development-update-2025-07), [crates.io development update, Jan 2026](https://blog.rust-lang.org/2026/01/21/crates-io-development-update): HIGH for the first-publish-needs-token rule.
- [Cargo publishing reference](https://doc.rust-lang.org/cargo/reference/publishing.html): HIGH (permanence, yank semantics, 10 MB limit).
- [winget: submit your manifest to the repository](https://learn.microsoft.com/windows/package-manager/package/repository): HIGH (automated validation, moderator review, installer must be downloadable).
- [GitHub REST: packages](https://docs.github.com/en/rest/packages/packages): LOW for the ghcr default-private and no-API-visibility-change claims (not confirmed by the search; confirm in the UI during P6).
- Training-knowledge items, not re-fetched (flagged MEDIUM or LOW inline): Apple notarization/stapling limits, library validation behavior, Homebrew cask Gatekeeper policy, crates.io new-crate rate limits, CUDA PTX/driver compatibility, SignPath Foundation terms, immutable releases behavior.
