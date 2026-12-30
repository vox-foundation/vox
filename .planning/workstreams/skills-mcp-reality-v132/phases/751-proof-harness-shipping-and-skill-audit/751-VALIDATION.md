---
phase: "751"
slug: "proof-harness-shipping-and-skill-audit"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2026-12-30"
---

# Phase 751 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo nextest |
| **Config file** | `.config/nextest.toml` |
| **Quick run command** | `~/dev/bin/run-watched -- cargo nextest run -p <touched crate> --test <target> --no-tests=fail <filter>` |
| **Full suite command** | Hosted pull request CI only. No workspace-wide run on this machine (751-CONTEXT.md, build limits) |
| **Estimated runtime** | Test time is seconds to about a minute; compile time was not measured |

Every filter runs with `--no-tests=fail`, so a filter that matches nothing is a failure and not a pass.

---

## Sampling Rate

- **After every task commit:** the task's own `<automated>` commands, one build at a time, in the background
- **After every plan:** pull request CI for that plan's branch (needs the user's permission to push)
- **Before `/gsd-verify-work`:** all merged plans green in hosted CI, and one nightly artifact run or release rehearsal linked for PROOF-02
- **Max feedback latency:** not set as a number; compile time on this machine under the one-build limit was not measured

---

## Per-Task Verification Map

`N` stands for `cargo nextest run --no-tests=fail`. "File exists" says whether the test target or file is on `origin/main` today.

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------|-------------|--------|
| 751-01-01 | 01 | 1 | PROOF-02 | T-751-01, 04, 05 | Handshake in a temp home; child always ended | integration | `N -p vox-cli --test it release_smoke` | no, W0 | pending |
| 751-01-02 | 01 | 1 | PROOF-02, PROOF-03 (read-only commands run) | T-751-02 | Local fixture only; gateway command stays out | integration, unit | `N -p vox-cli --test it release_smoke`; `N -p vox-cli --lib release_build release_smoke` | no, W0 | pending |
| 751-01-03 | 01 | 1 | PROOF-02 | — | N/A | contract | `N -p vox-cli --test command_catalog_paths_baseline`; `cargo build -p vox-cli` then `./target/debug/vox ci command-compliance` | yes | pending |
| 751-02-01 | 02 | 1 | PROOF-01 | T-751-07, 08 | Own key, loopback only | integration | `N -p vox-orchestrator-mcp --test it mcp_fixture` | no, W0 | pending |
| 751-02-02 | 02 | 1 | PROOF-01 | T-751-07 | As above | integration | `N -p vox-orchestrator-mcp --test it mcp_fixture_chat_turn mcp_fixture_one_dead` | no | pending |
| 751-02-03 | 02 | 1 | PROOF-01 | T-751-06 | Fixture named nowhere outside its crate | integration, source check | `N -p vox-orchestrator-mcp --test it mcp_fixture`; `git grep` check in the plan | no | pending |
| 751-03-01 | 03 | 2 | QUAL-01 | T-751-10 | Every `vox_` name is registered; no allowlist | static | `N -p vox-cli --test static_contracts bundled_skills`; `N -p vox-plugin-host --test plugin_skill_frontmatter_migration` | targets yes, module no | pending |
| 751-03-02 | 03 | 2 | QUAL-01 | T-751-09, 11 | Zero files read is an error | static, unit | `N -p vox-cli --test static_contracts bundled_skills vendor_skills`; `N -p vox-cli-ci --lib agentskills_compliance` | partly | pending |
| 751-03-03 | 03 | 2 | QUAL-02 | — | N/A | static | `N -p vox-cli --test static_contracts bundled_skills_have_one_copy` | no | pending |
| 751-04-01 | 04 | 2 | PROOF-03 | T-751-12 | Page text is parsed, never run | unit over the real pages | `N -p vox-cli --lib docs_cli_claims` | module yes, cases no | pending |
| 751-04-02 | 04 | 2 | PROOF-03 | T-751-12, 13 | One command name in `AGENTS.md` at most | unit, CI command | `N -p vox-cli --lib docs_cli_claims`; `cargo build -p vox-cli` then `./target/debug/vox ci ssot-drift` | module yes, cases no | pending |
| 751-05-01 | 05 | 3 | PROOF-02 | — | User decides | decision | none, see Manual-Only | n/a | pending |
| 751-05-02 | 05 | 3 | PROOF-02 | T-751-14, 15, 17 | Own port, home and `PATH`; no process left | integration, unit | `N -p vox-cli --test it release_smoke`; `N -p vox-cli --lib release_build release_artifacts release_smoke` | after 751-01 | pending |
| 751-05-03 | 05 | 3 | PROOF-02 | T-751-16, 19 | Only two known names placed, after the checksum; a failed replacement leaves `vox` unchanged | unit, contract | `N -p voxup place_tier_binaries`; `N -p vox-cli --lib toolchain_upgrade`; `ruby packaging/homebrew/render_test.rb`; `N -p vox-cli --test ci_workflow_contract` | files yes, cases no | pending |
| 751-05-04 | 05 | 3 | PROOF-02 | T-751-27 | The gap after an old upgrade is documented | CI command | `cargo build -p vox-cli` then `./target/debug/vox ci crate-api-sync --write` and `ci ssot-drift` | yes | pending |
| 751-06-01 | 06 | 3 | PROOF-04 | T-751-21 | Cited files exist | completeness check | shell comparison in the plan | n/a | pending |
| 751-06-02 | 06 | 3 | QUAL-02 | T-751-21 | Decision column left empty | completeness check | shell comparison in the plan | n/a | pending |
| 751-06-03 | 06 | 3 | QUAL-02 | T-751-20 | User decides | decision | none, see Manual-Only | n/a | pending |
| 751-06-04 | 06 | 3 | QUAL-02 | T-751-20, 22 | Remaining directories equal the user's choice | static | `N -p vox-cli --test static_contracts bundled_skills vendor_skills`; shell comparison in the plan | after 751-03 | pending |
| 751-07-01 | 07 | 4 | PROOF-02 | T-751-23, 24 | Unpack steps take named members only; `publish` on a tag push only | contract | `N -p vox-cli --test ci_workflow_contract`; `N -p vox-gui --test build_sidecar_test` | yes | pending |
| 751-07-02 | 07 | 4 | PROOF-02 | T-751-24 | Nothing released by a rehearsal | hosted run | none, see Manual-Only | n/a | pending |
| 751-07-03 | 07 | 4 | PROOF-02 (D-03) | T-751-25 | An unmeasured target stays open | log check | per target: job conclusion, commit and both smoke lines, loop in the plan | after 751-07 merges | pending |
| 751-08-01 | 08 | 3 | PROOF-02, PROOF-03 (read-only commands run on release binaries) | T-751-26 | A target counts only with its own successful job and every smoke line its commit must print | log check | per target: job conclusion, commit and smoke lines, loop in the plan | after 751-01 merges | pending |

*Status: pending, green, red, flaky*

---

## Recorded failure required before the fix

Each is run once on the test commit before its fix, and its shortest output goes into the plan's SUMMARY with the commit id. No failing test is merged.

| Requirement | Expected failure |
|---|---|
| PROOF-01 | No earlier behaviour exists. Three deliberate breaks must each turn a test red: one expected method removed, no server configured, the fixture's log write skipped |
| PROOF-02 | `vox mcp` answers that the server is not enabled in this build; `vox skill` is an unrecognized subcommand; with D-03, a tool call reports that `vox-orchestrator-d` cannot be started |
| PROOF-03 | The MCP how-to names a command that does not parse, in two JSON blocks |
| QUAL-01 | Four skills name unknown tools and one points at a missing file |
| QUAL-02 | The one-copy test lists the GSD skills found twice |

---

## Wave 0 Requirements

The framework exists. These files are created by the first task that needs them, in the test commit before the fix:

- [ ] `crates/vox-cli/tests/it/release_smoke.rs` — PROOF-02 (751-01, Task 1)
- [ ] `crates/vox-cli/tests/fixtures/smoke-skill/SKILL.md` — PROOF-02 (751-01, Task 2)
- [ ] `crates/vox-orchestrator-mcp/tests/fixtures/mcp_fixture_server.rs` and `mcp_fixture_replies.rs` — PROOF-01 (751-02, Task 1)
- [ ] `crates/vox-cli/tests/static_contracts/bundled_skills_lint_test.rs` — QUAL-01, QUAL-02 (751-03, Task 1)

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| The release artifact lists and adds skills and completes an MCP handshake | PROOF-02 | Release builds run only on hosted runners | 751-08: after 751-01 merges, read each target's job: its own conclusion, its commit, `release-smoke: OK vox <target>`, and `OK tool-call <target>` if that commit has the daemon smoke. The colour of the run is not evidence, because the build job has `continue-on-error: true` |
| Tool call, archive sizes, desktop bundles and job times with the daemon | PROOF-02 (D-03) | Hosted runners; needs the user's permission | 751-07 Task 2 (rehearsal), then Task 3 (tool call and job time per nightly target after merge) |
| Should releases contain the daemon? | PROOF-02 (D-03) | The user's decision | 751-05 Task 1; one answer for 751-05 and 751-07 |
| Are the v12.6 grades right? | PROOF-04 | A test can check that rows and files exist, not that a grade is correct | The user reads `751-V126-CLOSEOUT.md` at 751-06 Task 3 |
| Which bundled and plugin skills stay? | QUAL-02 (D-09) | The user's decision | 751-06 Task 3 |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify or Wave 0 dependencies, except the three user checkpoints
- [ ] Sampling continuity: no 3 consecutive tasks without automated verify
- [ ] Wave 0 covers all MISSING references
- [ ] No watch-mode flags
- [ ] Every filter run used `--no-tests=fail`
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
