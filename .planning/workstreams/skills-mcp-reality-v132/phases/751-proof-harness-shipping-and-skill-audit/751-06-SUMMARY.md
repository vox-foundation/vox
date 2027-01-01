---
phase: 751-proof-harness-shipping-and-skill-audit
plan: "06"
subsystem: skills
tags: [bundled-skills, gsd, data-loss, mcp-tools]
requires:
  - phase: 751-03
    provides: "branch base d7486fb93 with the skill check (not merged when this ran)"
provides:
  - "bundle of 16 skills and 7 plugin skills, as the owner decided on 2026-12-30"
  - "a new GSD milestone moves an existing plan to .planning/milestones/replaced-plan-<time> first"
  - "vox_gsd_verify_work fails without `passed` and records nothing"
affects: [752, 756]
actuals:
  tokens: 416500   # chars/4 over the full diff; almost all of it is deleted skill text
  tasks: 4         # tasks 1 to 3 were done before; this run did task 4 and two tool fixes
  commits: 10
commits: 10
plan_head_before: d7486fb9319c5dab83c8c969b548a41270390f39
plan_head_after: 9fb32a0630ebae0ba30fe7cf9b4358836b3633d9
tech-stack:
  added: []
  patterns: ["files that a tool would replace are renamed into a folder made with create_dir, so no folder is used twice"]
key-files:
  created: []
  modified:
    - crates/vox-orchestrator/src/planning/gsd/lifecycle.rs
    - crates/vox-orchestrator-mcp/src/{gsd_tools.rs,input_schemas/core_and_tasks.rs}
    - crates/vox-gui/src/commands/gsd.rs
    - crates/vox-plugin-catalog/catalog.toml
    - assets/skills/SOURCES.toml
    - crates/vox-cli/src/commands/ci/pre_push.rs
  deleted:
    - 29 folders in assets/skills
    - crates/vox-plugin-skill-{rag,v0}
key-decisions:
  - "The place of the old plan is told in the new STATE.md and in the tool description; the result type is shared and stays as it was"
requirements-completed: []   # QUAL-02 and PROOF-04 need the merge; hosted CI has not run
status: in-progress   # one asked check fails on older code: clippy -D warnings on vox-gui
---

# Phase 751 Plan 06: remove 31 skills, fix 12, and stop two GSD tools from losing data - Summary

The bundle holds what the owner chose. Starting a milestone no longer overwrites a plan, and a phase check without
a result is refused instead of recorded as passed.

Branch `v132/751-06-skill-removals` in `~/dev/_wt/vox-751-06`, on `d7486fb93`. Not pushed: that
needs the owner's yes.

## Commits

| Commit | Subject |
|---|---|
| 8420a01ad | test(gsd): a new milestone and a missing result must not lose data |
| 631c5968d | fix(gsd): move an existing plan away before a new milestone |
| c88189274 | fix(gsd): require the result of a phase check |
| 346cbcd30 | refactor(skills): remove 31 bundled skills |
| db8accf77 | fix(skills): make the GSD skills match what the tools do |
| 945e18983 | fix(skills): cut skill-creator to the writing guide |
| 3173d1101 | test(gsd): expect the tool's own error reply |
| 4dc3a1134 | fix(skills): correct four plugin skills |
| e16a44820 | fix(skills): name no missing folder in skill-creator |
| 9fb32a063 | fix(ci): keep pre-push from creating deleted crate folders again |

The removals are one commit, separate from every fix.

## Red before green

One run at `8420a01ad`, which holds the tests and no fix: `6 tests run: 2 passed, 4 failed`. The two that passed
guard what already worked (`new_milestone_follows_a_finished_one`, `gsd_mcp_end_to_end_lifecycle`).

```
new_milestone_keeps_every_earlier_plan:            left: 0  right: 1
new_milestone_changes_nothing_when_the_plan_cannot_be_moved:
                                                   started a milestone over an existing plan
gsd_verify_work_schema_requires_the_result:        left: Array [String("phase")]
                                                   right: Array [String("phase"), String("passed")]
gsd_verify_work_without_a_result_records_nothing:  recorded a result that was not given: # Phase 1: Verification
                                                   - **Verdict:** passed - **Evidence:** 2 of 3 tests failed
```

`set_aside_plan_puts_every_file_back_when_one_cannot_be_moved` came with the fix, because it calls the new function.
It has no red run.

The pre-push fault (deviation 5), test run before its fix, 0 of 1 passed:

```
a_deleted_crate_is_not_a_changed_crate:            left: ["crates/deleted", "crates/kept"]  right: ["crates/kept"]
```

## Green, at the final commit 9fb32a063

Everything was run again after the Mac restarted; no earlier result is used.

| Run | Result |
|---|---|
| all tests of `vox-plugin-catalog`, `vox-plugin-host`, `vox-cli-ci` | `801 tests run: 801 passed, 0 skipped` |
| named tests (skills, plugins, GSD, schemas, index, prompt, pre-push) in nine other crates | `583 tests run: 583 passed` |
| `vox-gui` tests named gsd | `4 tests run: 4 passed` |
| clippy `--all-targets -D warnings`: vox-cli, vox-cli-ci, vox-orchestrator, vox-orchestrator-mcp, vox-plugin-catalog, vox-plugin-host, vox-skills | exit 0 |
| clippy `--all-targets -D warnings`: vox-gui | **fails**, exit 101, on one older unused import (Known gaps); without `-D` that is the only warning |
| `cargo build -p vox-cli` | exit 0; the linker warns about a large section |
| `vox ci ssot-drift` | exit 0, `nested SSOT guards OK` |
| `vox ci crate-edges` | exit 0, `OK (682 live in-tree edges within baseline)` |
| `vox ci pre-push` | exit 0, `all checks passed in 83536ms`; its slow parts are left to CI |
| `vox ci plugin-skill-parity`, `plugin-catalog-sync`, `agentskills-compliance` | exit 0; 7 manifests, 16 rows, 23 skill files |
| plan check: folders against decisions | no difference |
| plan check: leftovers, text files and all files | 33 names, 0 leftovers |
| desktop type check | exit 0 |
| desktop tests related to the changed files | 22 files; see below |
| `git status` | clean |

Desktop tests: the first run was at load 130 and gave `8 failed | 278 passed`, all in `App.test.tsx` and
`Loquela.test.tsx`; the failures I could still read were time limits. Those two files again at load 45 to 51:
`86 passed (86)`. The first run and the type check were at e16a44820; the commit after it changes no desktop file.

## Tool faults

- **New milestone.** `init_new_milestone` first moves an existing ROADMAP.md, REQUIREMENTS.md, STATE.md and state.json
  to `.planning/milestones/replaced-plan-<unix ms>`. The folder is always a new one. If a file cannot be moved, the
  others are put back and the call fails before anything is written. The command line, the MCP tool and the desktop
  app all go through this function. The new STATE.md names the folder; so do the tool description and the command help.
- **Phase check.** `passed` is required in the parameters, the input schema and the desktop command. A call without it
  returns `"success": false` with `Missing required field 'passed'` and writes nothing.

## Acceptance criteria

| Criterion | Result |
|---|---|
| Remaining folders are exactly the kept and fixed rows | met, no difference |
| The removal commit deletes exactly the 31 dropped skills | met, compared with the table |
| In a kept skill the removal changes only a pointer to a dropped one | met: `brainstorming`, `gsd-new-milestone`, `gsd-progress` |
| No leftover without a reason | met: 33 names searched, 0 left, in text files and in all files |
| Every accepted leftover has a reason that fits | met: 80 lines |
| Minimum file count of the skill check | lowered from "more than 40" to "more than 22"; 23 files remain; said in the commit |
| `origin/main` is an ancestor before the push | **not met**: 751-03 is not merged and this branch may not be rebased or merged now |

## Accepted leftovers

80 lines in `751-SKILL-DECISIONS.md`: `doc-inventory.json` 23, dated documents 17, dated plans 14, the search test
snapshot `corpus.jsonl` 12, dated designs 6, four dated records that name the `gsd-code-review` command 4, the
docs-freshness ledger 2, `COVERAGE_MAP.md` 2. Not searched, as history: `.planning/`, `archive/` folders, changelogs.
`doc-inventory.json` was already out of date in 220 unrelated places; refreshing it changes 2905 lines.

## Deviations from Plan

1. **More places than the plan lists.** Counts and names in README files, NOTICE, docs, the built-in prompt,
   `mens/config/system_prompt.txt`, two adapted skills in `crates/vox-skills` and three desktop test files.
2. **The new MCP test was corrected after the fix** (3173d1101). It expected a transport error; the tool answers with
   an error reply. The part that proves nothing is recorded did not change.
3. **skill-creator needed a second commit** (e16a44820): the skill check rejected a mention of a folder it no longer has.
4. **skill-git and skill-testing now list tools they did not list before** (four git tools, `vox_coverage_report`), so
   `Plugin.toml` and `catalog.toml` changed too.
5. **One fix that was not asked for** (9fb32a063). `vox ci pre-push` ran the drift check on the deleted plugin folders
   too, which created them again, empty but for a cache. cargo then fails with `failed to load manifest for workspace
   member crates/vox-plugin-skill-rag`. A push would have broken the checkout. Hosted CI also runs `pre-push`; whether
   it would have hit this was not tried. Folders that no longer exist are now left out.
6. **SOURCES.toml only warns.** `vendor-skills.vox` still copies the original text over the local changes when it is
   run; the note says to make them again.

## Known gaps

- The desktop app always sends `passed: true` (slash command in `App.tsx`, button in `GsdStudioView.tsx`). A person
  presses it, but the app has no way to record a failed check.
- After `vox_gsd_complete_milestone` the next status call shows the milestone as active again. The skill says so; the
  tool was not changed.
- A new milestone that uses a phase number again still loads the old plan of that phase.
- Two test samples still say "30 MIT GSD skills" (`ops_gsd.rs`, `gsd_tools_e2e.rs`). They are stored text, not a count.
- `vox-gui` fails `clippy -D warnings` on an unused import, `chat_arena_branch.rs:18`. It is also on `main`, this branch
  does not touch the file, and `ci.yml` leaves that crate out of its workspace steps. Left alone.
- A checkout whose `crates/vox-plugin-skill-rag` or `-v0` holds an ignored `.vox` folder keeps that folder after
  pulling this, and cargo then fails until it is deleted. The two checkouts looked at have none.

## Failed or lost along the way

- Before the restart a test run that included the desktop crate stood still from 20:59 and held the shared build lock
  until the restart. Its build script starts a nested build when helper programs are missing; the repository's own
  notes say that this can deadlock, which is the likely cause. The final runs used placeholder files, as hosted CI does.
- An early script reported `exit 0` for every `vox ci` check, whatever happened. It was corrected and all were repeated.

## Not verified

- Hosted CI, Windows and Linux, and the full suites of the large crates.
- The changed Playwright spec `universal-palette.spec.ts` was neither type-checked nor run.
- No model was asked to use the rewritten skills, and the desktop buttons were not pressed.
- Each commit alone: only the last one was built and tested.

## Known Stubs

None.
