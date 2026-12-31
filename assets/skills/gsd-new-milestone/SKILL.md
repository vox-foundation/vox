---
name: gsd-new-milestone
description: "Start a project's first or next milestone — create the planning files, then fill in PROJECT.md, REQUIREMENTS.md and ROADMAP.md."
license: MIT
metadata:
  author: open-gsd
  version: "1.0.0"
  vox-category: gsd-workflow
  vox-stage: "Milestone Initialization"
---

# GSD New Milestone

> **Workflow Stage:** Milestone Initialization  
> **CLI:** `vox gsd new-milestone <version> "<title>"`  
> **MCP:** `vox_gsd_new_milestone`

## Objective

Start a project's first or next milestone — create the planning files, then fill in PROJECT.md, REQUIREMENTS.md and ROADMAP.md.

## Artifacts Managed

- `.planning/PROJECT.md`
- `.planning/REQUIREMENTS.md`
- `.planning/ROADMAP.md`
- `.planning/STATE.md`
- `.planning/state.json`

## Execution Protocol

1. Read `.planning/PROJECT.md`, `ROADMAP.md` and `STATE.md` if they exist. If the current milestone still has open phases, ask the user before you replace it.
2. Settle with the user what the milestone delivers, what it leaves out and its limits. Use `brainstorming` if it introduces unfamiliar subsystem boundaries.
3. Call `vox_gsd_new_milestone` before you write any of the files. Pass `version`, `title`, `start_phase` and `phases` (the number of phases). Give `start_phase` the number after the last used one: `.planning/phases/` keeps the old folders, and a used number would load the old plan.
   The tool moves an existing `ROADMAP.md`, `REQUIREMENTS.md`, `STATE.md` and `state.json` to a new folder `.planning/milestones/replaced-plan-*/`, names that folder in the new `STATE.md`, and writes new files with placeholder text.
4. Fill in the new files:
   - `PROJECT.md`: vision, non-goals, constraints and the active milestone. The tool only creates this file when it is missing.
   - `REQUIREMENTS.md`: under each `### Phase N` heading, testable requirements as `- [ ] **<ID>**: <text>`.
   - `ROADMAP.md`: one line `- [ ] **Phase N: <title>**` per phase. Keep the first line, and put nothing about this milestone below a `---` line: Vox stops reading there.
5. Call `vox_gsd_progress` and check that it shows your phases and requirements.

## Verification & Exit Criteria

- Any `VoxDb` mutations persist CAS hashes via `ops_gsd` without inventing synthetic metrics.
- **Next GSD step:** `/gsd-discuss-phase <N>` or `/gsd-plan-phase <N>`
