---
phase: 751-proof-harness-shipping-and-skill-audit
plan: "01"
subsystem: cli
tags: [vox-skill, vox-mcp, release-build, smoke-test, feature-gates]
requires: []
provides:
  - "`vox skill` and `vox mcp` compiled into every build; `vox openclaw` still behind `ars`"
  - "`smoke_vox_binary`, run by a PR test and by `vox ci release-build` on the unpacked `vox` archive"
affects: [751-04, 751-05, 751-07, 751-08]
actuals:
  tokens: 29500   # chars/4 over all changed lines, mostly regenerated files; hand-written part is about 6400
  tasks: 3
  commits: 9
commits: 9
plan_head_before: 51bae2147cc85a3c3e65499d9201e1b31b45c3a0
plan_head_after: 9eaf41b312fc2b353be7464c3d8bdea88990a9f7
tech-stack:
  added: []
  patterns: ["release smoke checks printed output, not only exit codes"]
key-files:
  created:
    - crates/vox-cli/src/commands/ci/release_smoke.rs
    - crates/vox-cli/tests/it/release_smoke.rs
    - crates/vox-cli/tests/fixtures/smoke-skill/SKILL.md
  modified:
    - crates/vox-cli/src/commands/ci/release_build.rs
    - crates/vox-cli/src/commands/mcp.rs
    - contracts/operations/catalog.v1.yaml
key-decisions:
  - "The smoke child gets VOX_SECRETS_KEYRING=off so it cannot read or write the OS keychain"
  - "Reader-map false positives were fixed by rewording code, not by adding an excuse entry"
requirements-completed: []   # PROOF-02 and PROOF-03 stay open until 751-08
status: complete
completed: 2026-12-30
---

# Phase 751 Plan 01: ship `vox skill` and `vox mcp` with a shared smoke - Summary

`vox skill` and `vox mcp` are in every build, and one smoke runs them in the PR test and in the release build.

**Update after the executor's report (2026-12-30):** the drift failure described under "Open: needs a
decision" is fixed. Pushed, draft PR vox-foundation/vox#996, not merged.

| Commit | What |
|---|---|
| 5f30d21db | Codex findings: a 2-minute limit per smoke command, isolated profile and plugin folders, an error when the server cannot be stopped |
| 583458063 | `mcp` classed as a long-lived daemon, so the GUI form refuses to run it; stale exemption removed |
| f3224498a | Merge of `main` at 2bf54702c; only generated line numbers conflicted |

On the merged tree: `82 tests run: 82 passed, 871 skipped`, `ssot-drift` exit 0, clippy exit 0,
`pre-push: profile fast, all checks passed`. The sections below are the executor's report as written.

**Release artifact proof: pending, 751-08.**

Branch `v132/751-01-ship-skill-mcp` in `/Users/brbrainerd/dev/_wt/vox-751-01`. 

## Commits

| Commit | Subject |
|---|---|
| 743a8e6d6 | test(cli): smoke a built vox with a real MCP handshake |
| 4d1bb1875 | fix(cli): build `vox mcp` into every vox |
| 493ab7838 | test(cli): require the smoke to add and show a skill |
| da474c7dc | fix(cli): build `vox skill` in every vox and smoke the release |
| 18a559dfa | chore(contracts): report `vox skill` and `vox mcp` as default commands |
| 886f4d978 | fix(cli): reword smoke errors that read as repo paths |
| 01af69092 | docs: refresh vox-cli source anchors after ungating `skill` |
| 1df6126df | fix(cli): read the smoke's tool list by JSON pointer |
| 9eaf41b31 | chore(gui): regenerate the surface registry for ungated `mcp` |

## Red before green

`release_smoke_passes_on_the_default_build`, `vox mcp` step, test commit `743a8e6d6` on base `51bae2147`:

```
`vox mcp` handshake failed; last stderr lines:
Error: Vox MCP server is not enabled in this build. Rebuild with: cargo build -p vox-cli --features mcp-server: the server ended before replying
     Summary [  20.051s] 1 test run: 0 passed, 1 failed, 242 skipped
```

Skill step, test commit `493ab7838` (on top of `4d1bb1875`):

```
`vox skill add .../crates/vox-cli/tests/fixtures/smoke-skill` failed with exit status: 2:
error[CLI_UNIQUE_LEAF_ELISION]: non-canonical invocation (expanded omitted parent group for unique subcommand `skill`); retry `... vox new skill add ...`
     Summary [  16.800s] 1 test run: 0 passed, 1 failed, 242 skipped
```

The plan expected clap's unknown-subcommand error. Vox instead read the missing `skill` as shorthand
for `vox new skill`. With `skill` compiled in it is a top-level command and the shorthand no longer applies.

## Green runs

| Run | Summary line |
|---|---|
| Task 1, `--test it release_smoke` | `1 test run: 1 passed, 242 skipped` |
| Task 1, `--lib release_smoke profile_tests` | `5 tests run: 5 passed, 701 skipped` |
| Task 2, `--test it release_smoke` | `1 test run: 1 passed, 242 skipped` |
| Task 2, `--lib release_build release_smoke` | `30 tests run: 30 passed, 680 skipped` (order test and both bad-archive tests listed) |
| Task 3, path baseline | `1 test run: 1 passed, 0 skipped` |
| Task 3, `--lib stub_commands... release_build release_smoke profile_tests` | `32 tests run: 32 passed, 678 skipped` |
| Task 3, core and ci label tests | `2 tests run: 2 passed, 762 skipped` |
| Existing neighbours, `--test it release_smoke command_sync band_b1_registry_coverage dispatch_preview config_gates_monotonic` | `10 tests run: 10 passed, 233 skipped` |
| Existing neighbours, `--lib release_ profile_tests command_catalog argv_normalize toolchain_upgrade latin_cmd cli_dispatch` | `89 tests run: 89 passed, 621 skipped` |
| Final sources, `--test it release_smoke` | `1 test run: 1 passed, 242 skipped` |
| Final sources, `--lib release_build release_smoke profile_tests stub_commands...` | `32 tests run: 32 passed, 678 skipped` |

The final-sources runs were at `1df6126df` plus the uncommitted generated TypeScript file that became `9eaf41b31`.

Other checks:

- `cargo check -p vox-cli`: passed (`Finished ... in 11m 19s`).
- `vox skill --help` exits 0. `vox openclaw --help` exits 2 with `error: unrecognized subcommand 'openclaw'`.
- `command-compliance OK (registry schema v1, 1137 operations)`, exit 0.
- A second run of the five named regenerators left the tree unchanged.
- `feature_gate: ars` count in the catalog: 132 on the base, 76 now (56 lower).
- The path baseline gained 56 lines, all `skill`, `ars/skill`, `ext/skill` or `ext/ars/skill`; none removed.
- In an empty home, `skill search smoke` and `skill info smoke-skill` exit 0 and print only
  "No skills matching 'smoke'" and "Skill 'smoke-skill' is not installed"; `skill list` prints "No skills installed."

## Dependency list

`cargo tree --locked -p vox-cli -e normal --prefix none`, sorted and de-duplicated, with the ` (*)` marker removed:
1008 lines before, 1008 lines after, `diff` empty. No `Cargo.toml`, `Cargo.lock`, `crate-edges` or
`fan-in` file changed.

## Assumption A1

Holds. `vox-cli` compiles without the mesh transport feature. The only change needed was dropping
`populi_startup` from the re-export list, as the plan said. No fallback was used.

## Open: needs a decision

`vox ci ssot-drift` at the final sources fails one stage:

```
ssot-drift  FAIL  gui_surface_registry: gui-surface-registry: coverage gate violations:
  - group `mcp`: stale exemption; group is represented with tier `GenericForm`
```

Cause: the gate counts every ungated command group as reachable through the GUI's generic command form,
so an exemption for it is stale. The plan assumed only the wording of that exemption would change.
I was not allowed to edit policy exceptions beyond that wording, so the entry is still there.

Proposed fix, delete these lines from `contracts/gui/coverage-exemptions.v1.yaml`:

```yaml
  - group: mcp
    owner: vox-cli
    reason: "Server CLI entry point; the GUI embeds the MCP runtime in-process rather than via CLI invocation."
    review_by: "2027-01-31"
```

I tried the deletion once and restored the file: the violation went away, and the only other failure was
the stale generated TypeScript file, which is now regenerated and committed. A full drift run with the
entry deleted was not done.

Consequence to weigh: the GUI then offers a generic form for `vox mcp`, a server that runs until its
client disconnects. The capability index already says `catalog_form: true` for it. What the GUI does when
that form is run was not tested.

## Deviations from Plan

**1. [Rule 2 - security] Keychain switched off in the smoke child.** The plan removes every `VOX_*`
variable, which also removes this machine's `VOX_SECRETS_KEYRING=off`. The OS keychain ignores `HOME`,
and the vault code writes a new master key to it when none is found. `smoke_command` now sets
`VOX_SECRETS_KEYRING=off`. Commit 743a8e6d6.

**2. [Rule 3] Drift stages the plan did not list.** `ssot-drift` also needed `wiki-sync --write`
(line anchors, 01af69092) and `gui-surface-registry --write` (9eaf41b31).

**3. [Rule 3] Reader-map false positives.** `reader_map` reads a literal starting `tools` as the repo's
`tools/` folder. Three error messages were reworded and `reply["result"]["tools"]` became
`reply.pointer("/result/tools")` (886f4d978, 1df6126df). `reader_map.rs` is unchanged.

**4. Small edits outside `files_modified`.** `main.rs` module doc said `vox skill` needs `--features ars`;
`installation.md`, `tut-first-app.md` and `surfaceRegistry.generated.ts` are generator output.
`vox-cli-research.generated.md` did not change.

**5. `origin/main` moved during execution.** It was `51bae2147` when the worktree was created and is
`9176c55a9` now, so `git merge-base --is-ancestor origin/main HEAD` no longer exits 0. A trial merge
(`git merge-tree`) has no conflicts. I did not rebase.

**6. Local tool refusals.** The shell guard refused an inline Python heredoc, `awk` with `$2` inside a
shell function, and a variable expanded into a `vox` argument. I used the Edit tool, ran `uptime` by
hand before plain cargo commands, and wrote the arguments literally. A helper script that waited for
load was killed at a 120 s limit before it started any build.

## Not verified

- The release artifact on the four targets (751-08). The success path of `smoke_packaged_vox` and its
  `release-smoke: OK vox <target>` line have no local test; only the two bad archives were run.
- Windows.
- `cargo clippy`, the full test suites of the touched crates, and hosted CI.
- Build size of the dist binary (assumption A6, 751-08).
- A full `ssot-drift` pass (see above).
- Only the handshake has a time limit in the smoke; the other commands rely on the job's own timeout.

The `vox` debug build prints a `__eh_frame section too large` linker warning. It was already there in the
pre-change run.

## Known Stubs

None. No entry was added to `.planning/WINDOWS.md`.

## Self-Check: PASSED

The three created files exist and all nine commits are ancestors of `HEAD`. The open drift failure above
is not covered by this self-check.
