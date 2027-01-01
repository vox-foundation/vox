---
phase: "752"
slug: "skills-reach-the-model"
# status lifecycle: draft (seeded by plan-phase) → validated (set by validate-phase §6)
# audit-milestone §5.5 distinguishes NOT-VALIDATED (draft) from PARTIAL (validated + nyquist_compliant: false) (#2117)
status: draft
nyquist_compliant: false
wave_0_complete: false
created: "2027-01-01"
---

# Phase 752 — Validation Strategy

> Per-phase validation contract for feedback sampling during execution.

---

## Test Infrastructure

| Property | Value |
|----------|-------|
| **Framework** | cargo nextest; wiremock scripted model; vitest for one GUI contract |
| **Config file** | `.config/nextest.toml` |
| **Quick run command** | `~/dev/bin/run-watched -- cargo nextest run -p vox-orchestrator-mcp --test it --no-tests=fail skills_` |
| **Full suite command** | Hosted pull request CI only. No workspace-wide run on this machine |
| **Estimated runtime** | Tests take seconds; compile time was not measured |

Every filter runs with `--no-tests=fail`, so a filter that matches nothing is a failure and not a pass.

---

## Sampling Rate

- **After every task commit:** the task's own `<automated>` commands, one build at a time, in the background
- **After every plan:** pull request CI for that plan's branch (needs the user's permission to push)
- **Before `/gsd-verify-work`:** all ten plans merged and green in hosted CI
- **Max feedback latency:** not set as a number; compile time under the one-build limit was not measured

---

## Per-Task Verification Map

All tests are in `crates/vox-orchestrator-mcp/tests/it/` unless a file is named. "W0" means the file is created by the task itself or by 752-01 Task 1.

| Task ID | Plan | Wave | Requirement | Threat Ref | Secure Behavior | Test Type | Automated Command (test name) | File Exists | Status |
|---------|------|------|-------------|------------|-----------------|-----------|-------------------------------|-------------|--------|
| 01-T1 | 01 | 1 | SKILL-01 | T-752-01 | Project skill absent from the prompt | chat turn | `skills_added_now_is_in_next_request` | W0 | pending |
| 01-T2 | 01 | 1 | SKILL-01 | T-752-03 | Broken files reported | chat turn + unit | `skills_edit_and_failure_are_visible` | W0 | pending |
| 02-T1 | 02 | 1 | SKILL-06 | T-752-35 | Parser keeps `Bash(...)` whole; empty differs from missing | unit (`vox-plugin-host`) | filter `allowed_tools` | W0 | pending |
| 02-T2 | 02 | 1 | SKILL-03 | T-752-04 | No path leaves the skill folder | unit (`vox-plugin-host`) | filter `skill_files` | W0 | pending |
| 03-T1 | 03 | 2 | SKILL-03, SKILL-01 | T-752-06 | `file` escape refused | chat turn | `skills_use_returns_full_text_and_file` | W0 | pending |
| 03-T2 | 03 | 2 | SKILL-03 | T-752-07 | Cuts are marked | chat turn + unit | `skills_use_returns_full_text_and_file` | W0 | pending |
| 03-T3 | 03 | 2 | SKILL-01 | T-752-08 | One registry | integration | `skills_one_registry` | W0 | pending |
| 04-T1 | 04 | 3 | SKILL-07 | T-752-09 | Fail closed | chat turn | `skills_project_skill_needs_trust` | W0 | pending |
| 04-T2 | 04 | 3 | SKILL-07, SKILL-01 | T-752-12 | Added skill trusted only while no file in it changes | chat turn | `skills_added_project_skill_is_offered`, `skills_added_skill_bundled_edit_revokes` | W0 | pending |
| 04-T3 | 04 | 3 | SKILL-07 | T-752-10 | No grant without a terminal | unit (`vox-cli-research`) + binary (`vox-cli`) | filter `trust`, `skills_trust_refused_without_terminal` | W0 | pending |
| 05-T1 | 05 | 4 | SKILL-03 (D-01) | T-752-14 | Discover stays untrusted | dispatch | `skills_use_then_edit_is_allowed` | W0 | pending |
| 05-T2 | 05 | 4 | SKILL-07 | T-752-15 | Remote import parks | unit (`vox-orchestrator`) | filter `floor` | yes | pending |
| 06-T1 | 06 | 4 | SKILL-04 | T-752-17, T-752-19 | Limits accumulate, missing fails closed | chat turns | `skills_active_is_per_session` | W0 | pending |
| 06-T2 | 06 | 4 | SKILL-04 | T-752-32 | Sessionless callers never share a limit | unit (`--lib`, `daemon_extra.rs`) | `skills_sessionless_callers_are_independent` | W0 | pending |
| 06-T3 | 06 | 4 | SKILL-08 | T-752-18 | Model cannot unload | chat turns | `skills_pin_disable_unload` | W0 | pending |
| 07-T1 | 07 | 5 | SKILL-06 | T-752-21, T-752-23, T-752-35, T-752-36 | Metacharacters refused; unknown-only denies; edits cannot widen | chat turn + unit | `skills_allowed_tools_limit_holds`, `skills_unknown_only_allowed_tools_denies`, `skills_limit_cannot_be_widened_by_edit` | W0 | pending |
| 07-T2 | 07 | 5 | SKILL-06 | T-752-24 | Offered tools narrowed | chat turn | `skills_allowed_tools_limit_holds` | W0 | pending |
| 08-T1 | 08 | 5 | SKILL-02 | T-752-27 | Installed never dropped | chat turn | `skills_installed_always_offered_and_omissions_named` | W0 | pending |
| 08-T2 | 08 | 5 | SKILL-02 | T-752-25 | Only registry text in the hint | chat turn + vitest | same test, plus `turnEventContract.test.tsx` | yes (GUI) | pending |
| 09-T1 | 09 | 6 | SKILL-05 | — | Unknown skill refused | task run | `skills_background_task_receives_body` | W0 | pending |
| 10-T1 | 10 | 7 | SKILL-06 | T-752-29, T-752-31, T-752-37 | Limit comes from the task object, not arguments or the current registry | task dispatch | `skills_task_inherits_limit`, `skills_limit_ignores_later_manifest_change` | W0 | pending |
| 10-T2 | 10 | 7 | SKILL-06 | T-752-30 | Restart keeps the limit | unit + integration (`vox-orchestrator`) | `skills_limit_survives_restart` | yes | pending |
| 10-T3 | 10 | 7 | SKILL-06 | T-752-34 | No follow-up, queue or relay escape | dispatch + unit | `skills_limited_caller_cannot_queue_elsewhere` | W0 | pending |

---

## Recorded failure required before the fix

Every SKILL requirement is `[new]`: the PR includes the test and its failing output on the commit before the change. No failing test is merged.

| Requirement | Test | Why it fails today |
|-------------|------|--------------------|
| SKILL-01 | `skills_added_now_is_in_next_request` | Chat reads a registry nothing fills |
| SKILL-02 | `skills_installed_always_offered_and_omissions_named` | After 752-01 the installed skill is cut by name order |
| SKILL-03 | `skills_use_returns_full_text_and_file` | Open schema, no folder, no `file`, cut at 6,000 characters |
| SKILL-04 | `skills_active_is_per_session` | One active skill, or (after #1041) forgotten at turn end |
| SKILL-05 | `skills_background_task_receives_body` | After #1041: no folder, unknown name accepted |
| SKILL-06 | `skills_allowed_tools_limit_holds`, `skills_unknown_only_allowed_tools_denies`, `skills_task_inherits_limit`, `skills_limit_survives_restart` | `allowed-tools` never read; task calls drop the limit; a restored task has none |
| SKILL-07 | `skills_project_skill_needs_trust`, `skills_added_skill_bundled_edit_revokes`, `skills_trust_refused_without_terminal` | No trust exists |
| SKILL-08 | `skills_pin_disable_unload` | Excluded skills can still be used; no unload |

---

## ROADMAP success criteria

| Criterion | Proved by |
|-----------|-----------|
| 1 | `skills_added_now_is_in_next_request` |
| 2 | `skills_use_returns_full_text_and_file` |
| 3 | `skills_active_is_per_session` and `skills_sessionless_callers_are_independent` |
| 4 | `skills_background_task_receives_body` |
| 5 | `skills_project_skill_needs_trust` |
| 6 | `skills_allowed_tools_limit_holds`, `skills_task_inherits_limit` and `skills_limit_survives_restart` |

---

## Wave 0 Requirements

- [ ] `tests/it/skills_chat.rs` with the scripted-model harness, added to `tests/it/main.rs` (752-01 Task 1)
- [ ] `pub(crate)` on the shared helpers in `tests/it/mcp_fixture_chat.rs` (752-01 Task 1)

No framework or package install is needed.

---

## Manual-Only Verifications

| Behavior | Requirement | Why Manual | Test Instructions |
|----------|-------------|------------|-------------------|
| Granting trust at a real terminal | SKILL-07 | Tests cannot be a terminal; only the refusal is automated | In a repository with a `.agents/skills` folder run `vox skill discover --trust-project`, answer yes, and check the next chat turn names the skill; then `--untrust-project` |

---

## Validation Sign-Off

- [ ] All tasks have `<automated>` verify
- [ ] Every new test has a recorded failure on the commit before its change
- [ ] Sampling continuity: no 3 consecutive tasks without an automated verify
- [ ] No watch-mode flags
- [ ] `nyquist_compliant: true` set in frontmatter

**Approval:** pending
