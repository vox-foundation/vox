---
phase: 751-proof-harness-shipping-and-skill-audit
plan: "03"
subsystem: skills
tags: [bundled-skills, static-contracts, agentskills-compliance, dedupe]
requires:
  - phase: 751-01
    provides: "branch base f3224498a (not merged when this ran)"
provides:
  - "PR check over assets/skills and crates/vox-plugin-*: unknown tool, invalid manifest, missing file, second copy"
  - "agentskills_compliance::run_at(root), which fails when it read no skill"
affects: [751-06, 752]
actuals:
  tokens: 20200   # chars/4 over the full diff; 1306 of its lines are deletions
  tasks: 3
  commits: 8
commits: 8
plan_head_before: f3224498ada1ad9e69930c7e3a7bed3a5ee252d3
plan_head_after: 1199c0ff16bfb33193f4b84d814a3f56272931a2
tech-stack:
  added: []
  patterns: ["skill text is checked against the tool registry; no allowlist, reword instead"]
key-files:
  created:
    - crates/vox-cli/tests/static_contracts/bundled_skills_lint_test.rs
  modified:
    - crates/vox-cli-ci/src/agentskills_compliance.rs
    - crates/vox-plugin-catalog/catalog.toml
    - assets/skills/{gsd-discuss-phase,browser-research,vox-graph,brainstorming}/SKILL.md
    - crates/vox-plugin-skill-v0/{v0.skill.md,Plugin.toml}
  deleted:
    - crates/vox-skills/skills/gsd/ (30 files)
    - scripts/sync-gsd-skills.vox
key-decisions:
  - "skill-v0 lists no save tool: vox_apply_structured_edit cannot create a file, so the plan's fallback was used"
requirements-completed: []   # QUAL-01 needs hosted CI; QUAL-02 also needs the keep/drop table (751-06)
status: complete
completed: 2026-12-30
---

# Phase 751 Plan 03: skill check and one copy of each skill - Summary

A test in `vox-cli` now fails when a bundled skill names a tool Vox does not have, has an invalid manifest,
points at a missing file, or exists twice. The five faulty skills are fixed and the 30 duplicates are gone.

Branch `v132/751-03-skill-check` in `/Users/brbrainerd/dev/_wt/vox-751-03`, on `f3224498a`. Not pushed.

## Commits

| Commit | Subject |
|---|---|
| 7885f5896 | test(cli): reject a bundled skill that names an unknown tool |
| 3d29be6cb | test(cli): reject an invalid skill manifest and a missing file |
| b76513950 | test(cli): reject a second copy of a skill |
| 3fcde3e95 | fix(skills): name only tools that Vox has |
| 9816658ff | fix(skills): point brainstorming at its guide and fail on an empty check |
| 281eb8ae4 | refactor(skills): keep one copy of each GSD skill |
| e0d636edc | chore(contracts): regenerate after the skill fixes |
| 1199c0ff1 | revert(ci): leave the reader map as it was |

## Red before green

One run at `b76513950`, which holds all three check commits and no fix, to save two cold builds.

Unknown tools (check commit `7885f5896`):

```
skills name tools that Vox does not have:
assets/skills/browser-research/SKILL.md: vox_browser_research
assets/skills/gsd-discuss-phase/SKILL.md: vox_search_query
assets/skills/vox-graph/SKILL.md: vox_discover
assets/skills/vox-graph/SKILL.md: vox_graphify_*
crates/vox-plugin-skill-v0/v0.skill.md: vox_write_file
crates/vox-plugin-skill-v0/Plugin.toml: vox_write_file
crates/vox-plugin-catalog/catalog.toml: vox_discover
crates/vox-plugin-catalog/catalog.toml: vox_write_file
```

Missing file (check commit `3d29be6cb`):

```
skills point at files that do not exist:
assets/skills/brainstorming/SKILL.md: skills/brainstorming/visual-companion.md
```

Second copy (check commit `b76513950`): 30 lines, `gsd-add-tests` to `gsd-verify-work`, nothing else. First line:

```
skills with a second copy:
gsd-add-tests: assets/skills/gsd-add-tests/SKILL.md, crates/vox-skills/skills/gsd/gsd-add-tests.skill.md
```

Empty check (test in `3d29be6cb`, run at `3fcde3e95`, before the fix in `9816658ff`):

```
FAIL vox-cli-ci agentskills_compliance::tests::run_at_rejects_a_root_without_skills
no skill was read: 0
Summary 12 tests run: 11 passed, 1 failed
```

Invalid manifest: no bundled skill has this fault, so it was only seen on planted ones. `run_at_rejects_an_invalid_manifest`
plants a skill with no `description` and one whose `name` differs from its directory; both are rejected.

## Comparison before deleting

By git blob at `2bf54702c`: `30 copies, 30 byte-identical`. The deleted directory held no other file.

## Green, on the final sources (1199c0ff1)

| Run | Result |
|---|---|
| `vox-cli --test static_contracts bundled_skills vendor_skills` | 10 run, 10 passed |
| `vox-cli-ci --lib agentskills_compliance reader_map` | 25 run, 25 passed |
| clippy `--all-targets -D warnings`, vox-cli, vox-cli-ci, vox-plugin-host, vox-plugin-catalog | exit 0 |
| `vox ci ssot-drift` | exit 0 |
| `vox ci pre-push` | `profile fast, all checks passed` |

Run at `e0d636edc`; the only later commit restores `reader_map.rs`:

| Run | Result |
|---|---|
| `vox-plugin-host --test plugin_skill_frontmatter_migration` | 9 run, 9 passed, `v0_skill_manifest` listed |
| `vox ci plugin-skill-parity`, `plugin-catalog-sync`, `agentskills-compliance` | exit 0; the last read 54 skill files |
| second run of the four generators | tree clean |

## Assumptions

- `vox_apply_structured_edit` can create a file: **false**. It reads the file first and returns
  "Failed to read file" (`compiler_tools.rs:922`). The save tool is absent from all four lists.
- A7: the first commits of `browser-research` (07265ca2f) and `vox-graph` (c18c7139a) are the owner's own and
  name no outside source. Nothing added to `SOURCES.toml` for them.

## Deviations from Plan

1. **Reader map edited, then reverted.** 7885f5896 added `vox-cli` as a reader of the plugin skills, with a message
   saying the check would not run otherwise. That was wrong; `vox ci affected-crates` gives the same answer without
   it. 1199c0ff1 restores the file, so its net change is zero.
2. **`vendor_skills_fixture_test.rs`:** `repo_root` became `pub(crate)` instead of being copied.
3. **`missing_files` handles `*`.** `claude-api` names `shared/managed-agents-*.md`; a pattern must match a file.
   For `scripts/x.py --help` only the path is checked.
4. **`tauriMock.ts`** says `assets/skills`, not `assets/skills/gsd-*`, because the field is a directory.
5. **`run_at` returns its findings in the error** instead of printing them, so a test can read them.

## Known gaps

- **A pull request that changes only `crates/vox-plugin-populi-mesh/populi.skill.md` does not run this check.** CI
  selects only that crate and `vox-cli` does not depend on it. The same holds for the `Plugin.toml` of the native
  plugins that `vox-cli` does not depend on. The reader map cannot list paths inside workspace crates.
- **The path search is wider than the acceptance criterion.** Besides the two JSON reports, closed-milestone records
  in `.planning/` still name the deleted directory or script (6 files). Left alone as history.
- `docs/agents/doc-inventory.json` still lists the 30 deleted files, as the plan expects. Say so in the PR text.
- `origin/main` is now 8881a0b68 and is not an ancestor of this branch. A trial merge has no conflicts, and `main`
  changed no skill, plugin, MCP contract or static-contract file since `2bf54702c`.

## Not verified

- Hosted CI, Windows, and the full suites of the touched crates.
- UI typecheck and Playwright; the only UI edits are one mock string and one generated file.

## Known Stubs

None. Nothing was added to `.planning/WINDOWS.md`.

## Self-Check: PASSED

The created file exists, the deleted paths are untracked, and all eight commits are ancestors of `HEAD`.
