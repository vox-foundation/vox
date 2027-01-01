---
phase: 751-proof-harness-shipping-and-skill-audit
plan: "05"
subsystem: release
tags: [release-archives, vox-orchestrator-d, vox-mcp, voxup, vox-upgrade, homebrew]
requires: ["751-01", "751-04"]
provides:
  - "The `vox` release archive holds `vox-orchestrator-d`; release-build proves one real MCP tool call from it"
  - "`voxup`, `vox upgrade` and the Homebrew formula place the daemon beside `vox`"
affects: [751-08]
actuals:
  tokens: 16000   # chars/4 over the whole diff
  tasks: 3
  commits: 12
commits: 12
plan_head_before: 5e57d363268d71b811f217cacbb05246197d9026
plan_head_after: 413ca15f0cfdadfa6a5c70d6a52276c09da4a7d0
tech-stack:
  added: []
  patterns: ["a smoke that starts the daemon owns its process group and proves its port is silent afterwards"]
key-files:
  created: []
  modified:
    - crates/vox-cli/src/commands/ci/release_build.rs
    - crates/vox-cli/src/commands/ci/release_smoke.rs
    - crates/vox-cli/src/commands/compile.rs
    - crates/vox-cli/src/commands/toolchain_upgrade.rs
    - crates/vox-cli/src/utils/release_artifacts/mod.rs
    - crates/vox-cli/tests/it/release_smoke.rs
    - crates/voxup/src/download.rs
    - crates/voxup/src/install.rs
    - packaging/homebrew/formula.rb.erb
    - packaging/homebrew/render_test.rb
    - .github/workflows/gui-macos.yml
    - .github/workflows/release-binaries.yml
    - docs/src/ci/binary-release-contract.md
    - docs/src/reference/cli.md
    - docs/src/reference/installation.md
key-decisions:
  - "The smoke's tool is `vox_validate_source`: it reads no files and has no side effects"
  - "The smoke checks the daemon's port, not its process group, because a container without an init process keeps zombies"
requirements-completed: []   # PROOF-02 stays open until a daemon built from this branch has answered (751-08)
status: complete
completed: 2026-12-30
---

# Phase 751 Plan 05: the daemon ships beside `vox` - Summary

The `vox` release archive now also holds `vox-orchestrator-d`, every installer in the plan places it, and
`vox ci release-build` deletes an archive whose `vox` cannot get one real tool call answered.

Branch `v132-751-05-ship-daemon` in `~/dev/_wt/vox-751-05`, base `5e57d3632`. Not pushed.

## Commits

| Commit | Subject |
|---|---|
| 438cd16ef | test(voxup): expect the daemon beside vox and an intact voxup |
| 35ff670ac | test(homebrew): expect the daemon to be installed beside vox |
| 3b6a17d81 | feat(homebrew): install vox-orchestrator-d when the archive has it |
| ce320df07 | ci(release): accept vox-orchestrator-d in the vox archive |
| dade58fa4 | refactor(cli): let a release archive hold several programs |
| 61b1c182f | test(cli): require one real tool call from a packed vox and its daemon |
| d29e7a854 | test(cli): expect `vox upgrade` to place the daemon with vox |
| 248629bca | fix(voxup): do not delete voxup when it is already in place |
| 4972a8575 | feat(voxup): place vox-orchestrator-d with vox |
| 1cd5295eb | feat(release): ship vox-orchestrator-d in the vox archive |
| 85f39cb43 | feat(cli): `vox upgrade` places vox-orchestrator-d with vox |
| 413ca15f0 | docs: say that the vox archive holds the daemon |

For the PR text: 248629bca fixes a bug that existed before this plan. `voxup` run from `~/.vox/bin`, as
`voxup update` is, deleted itself and then failed.

## Red

A tool call against `vox` without the daemon, which is what releases contain today:

```
"error": "could not reach or spawn vox-orchestrator-d: failed to spawn vox-orchestrator-d: No such file or directory (os error 2)"
"isError":true
```

voxup, tests of 438cd16ef: `163 tests run: 160 passed, 3 failed`

```
voxup deleted itself: Err(copy .../bin/voxup -> .../bin/voxup ... No such file or directory (os error 2))
place_tier_binaries_places_the_daemon_from_the_vox_archive ... FAILED
place_tier_binaries_leaves_vox_alone_when_the_daemon_is_stuck ... FAILED
```

vox-cli, tests of 61b1c182f and d29e7a854: `52 tests run: 47 passed, 5 failed`

```
packaged_smoke_rejects_an_archive_without_the_daemon ... FAILED
vox_archive_is_smoked_before_its_checksum: DAEMON is not in the vox step
upgrade_installs_the_daemon_from_the_archive: left: "old" right: "new"
upgrade_leaves_vox_alone_when_the_daemon_is_stuck: the daemon cannot be replaced: ()
upgrade_puts_the_old_daemon_back_when_vox_is_stuck: vox cannot be replaced: ()
```

Homebrew, tests of 35ff670ac: `4 runs, 17 assertions, 1 failures`. The two workflow steps, run on fake
archives before the edit: gui-macos rejected `vox` + daemon, build-apple failed in both member orders.

## Green, at 413ca15f0

```
voxup, all tests                          163 tests run: 163 passed, 0 skipped
vox-cli, named tests + ci_workflow_contract   130 tests run: 130 passed, 919 skipped
homebrew render_test.rb                   4 runs, 21 assertions, 0 failures
scoop render_test.rb                      8 runs, 32 assertions, 0 failures
release_smoke_daemon_answers_a_tool_call  PASS [22.176s] (borrowed daemon, see below)
clippy -D warnings, all targets, vox-cli and voxup    finished clean
vox ci ssot-drift                         nested SSOT guards OK
vox ci pre-push                           profile `fast` - all checks passed
```

The same tool call with a daemon beside `vox`:

```
{"success":true,"data":{"count":0,"diagnostics":[],"hir_validation_included":true, ...}}  "isError":false
port 50882 still answers: False
processes left in the group: []
```

The daemon was one that already lay in `~/dev/vox/target/debug` (built 2026-12-30 11:55,
commit unknown), used from a copy. It was **not** built from this branch.

## Acceptance criteria

| Criterion | Result |
|---|---|
| `origin/main` is an ancestor of HEAD before the push | **Not met** (exit 1); the coordinator rebases |
| Base failure of the tool call quoted | Met, above |
| Daemon test ignored by default, proof in 751-08 | Met; also run once here with the borrowed daemon |
| `release_package_value_enum_matches_the_shipped_tiers` passes | Met |
| Archive without the daemon is rejected and deleted | Met, by test |
| Both archive shapes covered for voxup and `vox upgrade` | Met |
| No change to `profiles.v1.yaml` or the install scripts | Met |
| gui-macos accepts exactly the two names and rejects others | Met, real step run on fake archives |
| cli.md changes only the `vox mcp` section | Met |
| The upgrade route was read in the code | Met: `install.sh` runs `voxup install default --tag` from the new release |
| `docs/src/api` clean | Met: `crate-api-sync --write` changed nothing, so there is no such commit |

## Deviations

1. `docs/src/ci/binary-release-contract.md` and `docs/src/reference/installation.md` were changed and are not
   in the plan's file list. Both listed the archive's or the install folder's contents without the daemon.
2. The workflow and Homebrew commits come before the archive change. No commit was built on its own; tests
   ran on the red state and on the final state.
3. The workflow steps have no permanent test beyond `ci_workflow_contract`; they were run once by a scratch
   script on fake archives.

## Not verified

- No dist build ran, so `vox ci release-build` was not run end to end. A full archive with both real programs
  was never unpacked and smoked; the parts were tested separately.
- Windows: nothing was run there. That replacing a daemon while it runs works, or fails with the described
  message, follows from reading code and was tested nowhere. Stopping the daemon by process tree is also untested.
- Linux: nothing was run there. The smoke needs a `kill` program in the ubuntu:22.04 build container.
- Whether the additional daemon build fits the job time limits (180 minutes in nightly-artifacts.yml).
- The messages about a daemon that is already running were read in the code, not checked by a test.

## Channels that still do not ship the daemon

The command-line Windows MSI (winget), the Debian package, the `bundle-release.yml` archives and the Docker image.

## Found, not fixed

`stage_binary` in `crates/vox-cli-core/src/daemon_ipc/process_supervision.rs` copies the daemon beside `vox`
into `~/.vox/bin` only when its modification time is newer. Unpacking keeps the build time, so after an upgrade
an older daemon that was staged later than the new one was built could stay in use. Read in the code, not reproduced.

## Self-Check: PASSED

All 12 commits are on the branch, the worktree is clean, and no process or port of these runs is left.

## After the executor's report

`origin/main` (with 751-01) is merged in (`4f32d3d3b`), so D-01 is met. Review fixes: `bb7e57895` (red), `2d6f3f4ac`, `4d49dbb48`; see 751-DOUBT-LOG.md. The stale staged daemon listed under "found, not fixed" is fixed.
On `4d49dbb48`: voxup and vox-cli-core 272/272, vox-cli selection 162/162, daemon tool call passed (daemon from another checkout, commit unknown), clippy, ssot-drift and pre-push pass.
