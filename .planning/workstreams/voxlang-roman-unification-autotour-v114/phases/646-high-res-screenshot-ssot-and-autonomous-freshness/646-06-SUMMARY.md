---
phase: 646-high-res-screenshot-ssot-and-autonomous-freshness
plan: 06
subsystem: docs-screenshots
tags: [screenshots, gui-tour-parity, github-actions, bot, freshness]
requires: [646-05]
provides:
  - ".github/workflows/axis-tour-refresh.yml: daily + dispatch draft-PR bot on bot/axis-tour-refresh"
  - "gui_tour_parity::Freshness {Strict, Advisory}, check_in_with, `--advisory-freshness` flag"
  - "docs-deploy.yml no longer regenerates captures at deploy time"
affects: [646-07]
key-files:
  created:
    - .github/workflows/axis-tour-refresh.yml
  modified:
    - .github/workflows/nightly-report.yml
    - .github/workflows/docs-deploy.yml
    - crates/vox-cli-ci/src/gui_tour_parity.rs
    - crates/vox-cli-ci/src/cmd_enums.rs
    - crates/vox-cli/src/commands/ci/run_body.rs
    - crates/vox-cli/src/commands/ci/pre_push.rs
decisions:
  - "Task 1 decided by the owner (646-DECISIONS.md): advisory-on-pr. This is the single deliberate loosening of a fail-closed gate (repo rule: ratchets only tighten); it is stated in the Freshness doc comment and the pre-push step comment."
  - "Only the gui_source_blake3 mismatch is downgraded. A missing or empty fingerprint, the legacy sha256 field, pixel tampering, empty or missing captures, resolution, orphan files, duplicate shots, alt text, mirrors and consumers stay blocking."
  - "check_in stays strict; the bot and refresh-axis-tour.vox use strict --check, only pre-push and the explicit flag use Advisory."
metrics:
  completed: 2026-12-18
status: complete
actuals:
  tokens: 5300
  tasks: 3
  commits: 2
plan_head_before: 2b182e44198d264db864dc123c604c378b12e93f
plan_head_after: ca12f62362c53e069d2763925c2bc5cb8e93b57b
---

# Phase 646 Plan 06: Drift policy and refresh bot Summary

A scheduled job now recaptures and opens a draft PR when screenshots fall behind the GUI source, and GUI PRs only warn about that one condition; the deploy-time refresh that published uncommitted pixels is gone.

## Commits

- 71890e490 ci(646): scheduled draft-PR bot refreshes Axis screenshots on GUI drift (Task 2)
- ca12f6236 feat(646): warn instead of fail when screenshots predate the GUI source (Task 3)

Task 1 was a checkpoint already decided by the owner (`advisory-on-pr`); no commit.

## Task 2: the bot

`axis-tour-refresh.yml` (`name: Axis Tour Refresh`, cron `41 5 * * *` plus `workflow_dispatch`), modelled on docs-drift-refresh.yml: top-level `permissions: contents: read`, write scopes (`contents`, `pull-requests`) only on the one job, `concurrency` with `cancel-in-progress: true`, `timeout-minutes: 150`, `persist-credentials: false`, token `secrets.SSOT_AUTOREGEN_TOKEN || github.token` (the existing pattern, no new secret).

Flow: build vox, run strict `gui-tour-parity --check` (exit recorded as `drift=true|false`, job never fails on it); only when drifted: pnpm + node + UI/docs installs, fonts (`fonts-dejavu-core fonts-liberation`, as docs-quality.yml) and Playwright chromium, then `vox run scripts/docs/refresh-axis-tour.vox`. The commit step lists changed tracked and new untracked files and fails with `::error::` if any is outside the allowlist (`docs/src/assets/axis/`, `crates/vox-gui/assets/{screens,tours}/`, `tour-manifest.v1.json`, `cv-before-after.v1.json`), stages only the allowlist, re-asserts the staged set, exits 0 if nothing is staged, then force-with-lease pushes `bot/axis-tour-refresh` and `gh pr create --draft` (or reports the existing PR). It never merges. No `github.event.*` value is interpolated into any `run:`.

Pinned SHAs: `actions/checkout@9c091bb21b7c1c1d1991bb908d89e4e9dddfe3e0` (v7.0.0, reused from the template), `Swatinem/rust-cache@d1527c8f67ef9af357290475d4af4b0fab8f12e0` (v2.9.3, reused from ci.yml), `pnpm/action-setup@73e46992e05b19abd31f2f3c20e0e7370d762115` (v6) and `actions/setup-node@8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce` (v7), the last two resolved with `gh api repos/<owner>/<repo>/commits/<tag>`. Rust cache is `save-if: false` (read-only) and setup-node uses `package-manager-cache: false`.

`nightly-report.yml` lists `Axis Tour Refresh`. `docs-deploy.yml` lost the `refresh_axis_tour` input and the "Optional workflow_dispatch VoxAxis Auto-Tour Refresh" step; a comment now points at the bot. `git grep refresh_axis_tour` outside `.planning/` finds only the script filename `refresh-axis-tour.vox`; no doc referenced the removed input.

## Task 3: the gate

`Freshness::{Strict, Advisory}`; `check_in_with(root, freshness)`; `check_in` is `check_in_with(.., Strict)`. In Advisory the manifest-vs-computed `gui_source_blake3` mismatch becomes a `warning:` line on stdout naming both hashes, everything else is unchanged. `vox ci gui-tour-parity --advisory-freshness` exposes it and pre-push calls the advisory variant (label: `vox ci gui-tour-parity --check --advisory-freshness`).

## Verification (real output)

- `cargo nextest run -p vox-cli-ci gui_tour_parity`: 22 run, 22 passed (3 new). `cargo check -p vox-cli`: finished, no errors.
- New tests: `advisory_freshness_turns_only_gui_source_drift_into_a_warning` (strict fails, advisory passes with exactly one warning naming `manifest=` and `computed=`); `advisory_freshness_keeps_every_integrity_check_blocking` (on a workspace whose GUI source is also stale, Advisory still fails: pixel tampering, below-declared resolution, empty capture, orphan file, missing alt text, duplicate shot, and the error never contains the freshness line); `advisory_freshness_does_not_excuse_a_missing_fingerprint`.
- Mutation proof: changing the final guard to `if !violations.is_empty() && freshness == Freshness::Strict` (Advisory swallows every violation) failed `advisory_freshness_keeps_every_integrity_check_blocking` and `advisory_freshness_does_not_excuse_a_missing_fingerprint`; restored, `cmp` against the saved copy confirmed byte-identical, 22/22 pass again.
- Workflow guards (existing binary is stale, run with `VOX_SKIP_FRESHNESS_CHECK=1`): `workflow-concurrency-guard`, `workflow-scripts`, `node-pnpm-ssot-guard`, `cache-key-lint`, `toolchain-workflow-lint`, `required-context-guard`, `preview-trust-audit` all OK. `cargo nextest run -p vox-cli-ci workflow_policy_guard workflow_permissions_guard workflow_concurrency_guard`: 18/18 passed, including `repo_workflows_satisfy_policy` and `repo_workflows_pass_in_strict_mode`, which read the new workflow from disk.

## Deviations from Plan

- The plan's verify step runs `./target/debug/vox ci pre-push`. The prebuilt binary is 3 commits stale and a rebuild plus full pre-push exceeds the lean-verification budget, so I ran the individual guards and the repo-workflow unit tests listed above instead. The hosted `ssot-drift` / pre-push gate remains the final check.
- [Rule 3] The allowlist check uses `git diff --name-only` plus `git ls-files --others --exclude-standard` instead of `git status --porcelain`, which avoids rename/quoting syntax; the covered set is the same.

## Not done / needs a human

- Not run live: the workflow was not triggered (instructed not to). First real run needs `workflow_dispatch` once after merge; the Playwright capture in CI has never run on ubuntu with these fonts, so the first refresh PR should be eyeballed for font-rendering diffs against the committed shots.
- `docs/src/reference/cli-command-surface.generated.md` lists CLI flags and is generated; I did not hand-edit it. CI `ssot-autoregen` should regenerate it for the new `--advisory-freshness` flag.
- `SSOT_AUTOREGEN_TOKEN` is the only optional setup (already used by the other bots); without it the draft PR opens but required checks must be started by hand.

## Known Stubs

None.

## Self-Check: PASSED

Files exist (axis-tour-refresh.yml, modified workflows and Rust files); commits 71890e490 and ca12f6236 are ancestors of HEAD.
