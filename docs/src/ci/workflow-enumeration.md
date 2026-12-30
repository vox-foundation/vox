---
title: "Workflow enumeration (GitHub Actions)"
description: "Official documentation for Workflow enumeration (GitHub Actions) for the Vox language. Detailed technical reference, architecture guides,"
category: "CI & Quality"
training_eligible: true

schema_type: "TechArticle"
---

# Workflow enumeration (GitHub Actions)

One row for each file in `.github/workflows`. `workflow_policy_guard`, part of `vox ci ssot-drift` and so of the required check, fails when a row is missing, left over, or has other triggers than the file. Triggers are in alphabetical order.

Cost is the median of runner minutes per run, added up over all jobs, and the number of runs per week, measured from 18 to 30 December 2026. "Rare" means less than one run in two weeks.

| File | Triggers | Purpose | Cost |
|------|----------|---------|------|
| `.github/workflows/axis-tour-refresh.yml` | schedule, workflow_dispatch | Daily, 05:41 UTC. When the GUI source changed since the last tour, captures the tour shots again and opens or updates one draft PR. Never merges. | 8 min; 5/week |
| `.github/workflows/bench-nightly.yml` | schedule, workflow_dispatch | Daily, 03:17 UTC. Criterion benchmarks of `vox-compiler`; fails when compiling a hello-world takes more than 50 ms on average. | 1 min; 4/week |
| `.github/workflows/bundle-release.yml` | release, workflow_dispatch | Builds, verifies and uploads the distribution bundles of a published release. | rare |
| `.github/workflows/cache-seed.yml` | schedule, workflow_dispatch | Every 6 hours. Builds the workspace tests on `main` and saves the caches that PR jobs restore; PR jobs never write one. | 16 min; 15/week |
| `.github/workflows/ci-liveness.yml` | schedule, workflow_dispatch | Daily, 12:00 UTC. Opens an issue when a scheduled workflow has stopped running or a deploy has not succeeded within its age limit. | 1 min; 4/week |
| `.github/workflows/ci-telemetry.yml` | schedule, workflow_dispatch | Hourly. Appends each finished run, with job and step times, to the `ci-metrics` branch. The costs in this table come from there. | 3 min; 15/week |
| `.github/workflows/ci.yml` | merge_group, pull_request | **The PR gate.** All jobs GitHub-hosted. **`build`** (`ubuntu-latest`, 30 min) — builds `vox` and the CI tools once for the whole run, picks the **affected crates** and plans the test shards; additionally `cargo deny check licenses bans sources` when dependencies changed. A pull request that changes only files nothing reads compiles nothing, and `linux` and `tests` are skipped. **`linux`** (`ubuntu-latest`, 30 min) — `vox ci pre-push` fast tier, the architecture check, then `cargo clippy` on the affected crates, and `cargo doc` with `-D warnings` when a toolchain bump is detected (a bump swaps the tests for that). **`tests`** (`ubuntu-latest`, 30 min each) — `cargo nextest run` on the affected crates in up to five shards; waits for `build`, not for `linux`. **`ui`** (`ubuntu-latest`, 30 min) — typecheck + vitest + Playwright, and runs only when the PR touches `crates/vox-gui/**`; the same job checks the VS Code extension and the visualizer when theirs change. **`gui-rust`** (`ubuntu-latest`, 30 min) — `cargo test -p vox-gui`, when the PR touches vox-gui or the code, policy and contracts its tests read; the same job tests the cargo shim when it changes. **`metal`** (`macos-latest`, 30 min) — `cargo check` of the Metal plugin, when the plugin, a patched crate it builds with, `ci.yml` or `setup-rust` changes; it runs no Metal tests. **`windows`** (`windows-latest`) — advisory, non-blocking compile check, `merge_group` only, and only when **`changes`** finds a Windows-relevant change or cannot tell; the nightly runs the same command every day. **`gate`** (`ubuntu-latest`) — the branch-protection required context, named `Check, Build, and Test (Rust)`; one step, which asserts `build`, `linux`, `ui` and `gui-rust` reported `success` (and `tests` and `metal`, when due). **`ssot-autoregen`** (`ubuntu-latest`) — non-required PR helper that regenerates the committed SSOT artifacts and commits them back to the PR branch when `build` finds them out of date; `tests` waits for it, but runs whatever its result, unless its commit starts a new run. Optional shell twins: [`scripts/README.md`](../adr/index.md). Intentional duals: [command-surface-duals](command-surface-duals.md). | 74 min; 297/week |
| `.github/workflows/codeql.yml` | schedule, workflow_dispatch | Weekly, Monday 04:30 UTC. CodeQL security analysis of Rust and JavaScript/TypeScript. Too slow for PRs. | 130 min; about 1/week |
| `.github/workflows/cr-l-gates.yml` | pull_request, schedule, workflow_dispatch | Weekly, and on PRs that change the audit code or its inputs. `vox audit --gate all` against the release baseline, and the evidence-ledger lint. | 11 min; 79/week |
| `.github/workflows/cr-l8-corpus-feedback.yml` | pull_request, schedule, workflow_dispatch | Daily, 05:41 UTC, and on path-filtered PRs. Corpus-feedback report, stdlib coverage parity, and `vox check` on `scripts/`. | 28 min; 210/week |
| `.github/workflows/deploy-hetzner.yml` | workflow_dispatch | Deploys to the Hetzner Coolify VPS. Gate 1 only builds `vox-cli`; gates 2 to 4 deploy, poll Coolify and probe the public `/health`. | 29 min; only by hand |
| `.github/workflows/differential-gate-nightly.yml` | schedule, workflow_dispatch | Daily, 07:17 UTC. Runs the golden examples in the interpreter and as native code and compares the results. | 20 min; 4/week |
| `.github/workflows/distribution-parity.yml` | pull_request, push | Path-filtered. Tests of `voxup` that keep the distribution and toolchain contracts in step with the crates. | 6 min; 62/week |
| `.github/workflows/docker-eval.yml` | schedule, workflow_dispatch | Daily, 03:00 UTC. Builds and pushes the `vox-eval` image. | 66 min; 4/week |
| `.github/workflows/docker-telemetry.yml` | workflow_dispatch | Builds and pushes the telemetry server image that `docker/vox-telemetry.compose.yml` uses. Dormant. | rare |
| `.github/workflows/docs-deploy.yml` | push, release, workflow_dispatch | Path-filtered on `main`. Lints the docs, builds the Starlight site, deploys it to GitHub Pages and Cloudflare Pages, and smoke-tests the live site. | 9 min; 29/week |
| `.github/workflows/docs-drift-refresh.yml` | schedule, workflow_dispatch | Daily, 04:23 UTC. Refreshes the docs freshness ledger, findings and test inventory in a bot PR, and proposes external-link fixes in a separate one. | 18 min; 2/week |
| `.github/workflows/docs-quality.yml` | pull_request, push | Path-filtered. Doc lint, doctests, tutorial tests, drift gate, internal links, Starlight build and browser checks of the built site. Not required for a merge. | 26 min; 176/week |
| `.github/workflows/docs-self-heal.yml` | schedule, workflow_dispatch | Daily, 05:15 UTC. Checks doc claims with an LLM and opens at most three draft PRs. Never merges. | 25 min; 6/week |
| `.github/workflows/gitleaks.yml` | pull_request, push, schedule, workflow_dispatch | Scans the repository and the commits of a PR for secrets; also daily, 05:00 UTC. | 1 min; 256/week |
| `.github/workflows/gui-macos.yml` | workflow_call | Builds the macOS desktop app with the `vox` binaries that `release-binaries.yml` built. Only called from there. | counted in its caller |
| `.github/workflows/gui-sidecar-fingerprint.yml` | pull_request | Advisory Tauri/sidecar fingerprint; always green + `native-sidecar-change` label. | <1 min; 247/week |
| `.github/workflows/harness-eval-nightly.yml` | schedule, workflow_dispatch | Daily, 09:00 UTC. Live evaluation with a paid model through OpenRouter; opens a PR with the results. | 17 min; 5/week |
| `.github/workflows/ml_data_extraction.yml` | workflow_dispatch | Extracts the training corpus and fine-tunes a model. Only by hand: training needs a GPU runner, and none is registered. | rare |
| `.github/workflows/mobile-e2e-android.yml` | schedule, workflow_dispatch | Daily, 03:00 UTC. Generates the Android project of `apps/vox-mental-tracker` and checks that the Tauri workspace exists. Starts no emulator. | 26 min; 4/week |
| `.github/workflows/mobile-eas-build.yml` | merge_group, pull_request, push, workflow_dispatch | Generates the Expo app and bundles it: in the merge queue when a change can affect it, on `main` for its paths, and on PRs with the label `full-ci`. The EAS cloud build is started by hand. | 15 min; 97/week |
| `.github/workflows/mutation-nightly.yml` | schedule, workflow_dispatch | Daily, 13:00 UTC. `cargo mutants` on `vox-compiler`, in shards (config `.cargo/mutants.toml`). | 46 min; 4/week |
| `.github/workflows/nightly-artifacts.yml` | schedule, workflow_dispatch | Daily, 07:00 UTC. Builds the release artifacts, GUI and plugins into a draft prerelease, so that release problems show before a tag. Never publishes. | 676 min; 4/week |
| `.github/workflows/nightly-report.yml` | workflow_run | Runs after each scheduled workflow. Opens a `nightly-failure` issue when one fails and closes it when it passes again. | <1 min; 111/week |
| `.github/workflows/nightly.yml` | schedule, workflow_dispatch | **The slow lanes** (180-min cap, 06:00 UTC). The `full` job (full-workspace clippy, rustdoc, nextest, doctests, `cargo deny`, `cargo audit`), guards, compiler gates, coverage, `audits` (TOESTUB-full, build timings, feature matrix, mens gate), the GUI Playwright and relaunch checks, compose and Docker smoke builds, and `windows-cache-seed`, which seeds the cache that the advisory merge-queue Windows leg reads. | 777 min; 4/week |
| `.github/workflows/os-compat-report.yml` | schedule, workflow_dispatch | Weekly, Monday 06:00 UTC. Scans the code for platform-specific parts and uploads a report. | 16 min; about 1/week |
| `.github/workflows/pr-size.yml` | schedule, workflow_dispatch | Hourly. Labels PRs with size:XS–XXL from non-test LOC. | 1 min; 93/week |
| `.github/workflows/pr-vouch.yml` | issue_comment, push, schedule, workflow_dispatch | Hourly, and on a comment or a change of `.github/VOUCHED.td`. Labels PRs by how trusted the author is. | <1 min; 120/week |
| `.github/workflows/release-binaries.yml` | push, workflow_dispatch | Builds the release for a version tag, or rehearses it by hand without a tag: matrix **`vox ci release-build --package all`** for Linux x64, Windows x64, macOS x64 + **Apple Silicon** (`aarch64-apple-darwin`), using **`cargo run --locked`**. Each matrix job builds and smoke-tests `vox` and `vox-ml-cli` archives (`vox --version`, `vox-ml-cli --help`) before upload; publish job merges `checksums.txt`. See [binary release contract](binary-release-contract.md). | 996 min; 2/week |
| `.github/workflows/release-crates.yml` | push | Publishes `voxup` and the plugin SDK crates to crates.io for a stable version tag, after a reviewer approves. | rare |
| `.github/workflows/release-gui.yml` | push, workflow_dispatch | Builds the desktop app for a version tag and adds it to the draft release. macOS comes from `gui-macos.yml`. | 211 min; 2/week |
| `.github/workflows/release-homebrew.yml` | release, workflow_dispatch | Tests the Homebrew formulae of a stable release and pushes them to the tap. | rare |
| `.github/workflows/release-installers.yml` | push, workflow_dispatch | Builds and checks the installers for a version tag. The end-to-end install tests are started by hand after publishing. | 153 min; 2/week |
| `.github/workflows/release-prepare.yml` | workflow_dispatch | Works out the next version from the commits and opens the release PR. | rare |
| `.github/workflows/release-promote.yml` | workflow_dispatch | Publishes a checked draft release, then starts the Homebrew, Scoop and WinGet workflows. The only workflow that may publish one. | rare |
| `.github/workflows/release-scoop.yml` | release, workflow_dispatch | Pushes the Scoop manifests of a stable release to the bucket. | rare |
| `.github/workflows/release-winget.yml` | release, workflow_dispatch | Renders and validates the WinGet manifests of a stable release, and submits them when the package already exists there. | rare |
| `.github/workflows/scorecard.yml` | schedule, workflow_dispatch | Weekly, Monday 06:29 UTC. OpenSSF Scorecard, a report on supply-chain settings. | 1 min; about 1/week |
| `.github/workflows/setup-e2e.yml` | schedule, workflow_dispatch | Daily, 02:00 UTC. Sets Vox up on clean Linux, Windows and macOS runners, twice, to prove that a second run changes nothing. | 168 min; 4/week |
| `.github/workflows/thread-transfer-report.yml` | workflow_run | Runs after `CI`. Trusted default-branch publisher for transfer-budget PR comments (never executes PR code). | <1 min; 225/week |
| `.github/workflows/ts-emit-noemit.yml` | pull_request, push | Path-filtered. Type-checks the generated TypeScript, and proves that the check fails on bad TypeScript. | 14 min; 18/week |
| `.github/workflows/version-tag-guard.yml` | workflow_call | First job of the release workflows: the tag must match the version in `Cargo.toml`. | counted in its caller |
| `.github/workflows/vox-mental-tracker.yml` | pull_request, push | Path-filtered. `vox check`, Vitest, Playwright and contract checks of `apps/vox-mental-tracker`. | 68 min; 2/week |
| `.github/workflows/workflow-lint.yml` | pull_request, push | Runs when a workflow changes. actionlint, and zizmor as advice. | <1 min; 71/week |

**Every gate, nightly, and release lane runs on a GitHub-hosted runner.** There is no self-hosted fleet; the labelled pools this page used to describe were retired with it (Tasks 9/10/14 of `docs/superpowers/plans/2026-09-22-ci-audit-remediation.md`). The only `self-hosted` labels left are the GPU lanes in `ml_data_extraction.yml` and the skipped `mens-candle-cuda` plugin row, which have **zero registered runners** and therefore starve — see [runner contract](runner-contract.md) §Runners. Keep `runs-on` explicit per job.

> **GitLab mirror retired (2026-06-03).** The `.gitlab-ci.yml` mirror that
> once tracked these Rust guards, tests, docs, and ML jobs has been **deleted**;
> GitHub Actions (`.github/workflows/`) is the sole CI surface and GitLab CI is
> no longer a supported target. The old GitLab CI guard job listing and the
> GitLab↔GitHub job-parity table that previously lived here are gone with it.

`vox-workflow-runtime` tests also validate representative interpreted journal event rows against `contracts/workflow/workflow-journal.v1.schema.json` (including retry and mesh event families across feature modes), so CI catches v1 contract drift in both event shape and replay paths. The compose and Docker smoke jobs live in `nightly.yml`; see [deployment compose SSOT](../reference/deployment-compose.md).

