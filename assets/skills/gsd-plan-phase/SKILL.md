---
name: gsd-plan-phase
description: "Create detailed wave-ordered PLAN.md artifacts with verification assertions and PlanNode DAG mapping."
license: MIT
metadata:
  author: open-gsd
  version: "1.0.0"
  vox-category: gsd-workflow
  vox-stage: "Phase Planning"
---

# GSD Plan Phase

> **Workflow Stage:** Phase Planning  
> **CLI:** `vox gsd plan-phase <phase>`  
> **MCP:** `vox_gsd_plan_phase`

## Objective

Create detailed wave-ordered PLAN.md artifacts with verification assertions and PlanNode DAG mapping.

## Artifacts Managed

- `.planning/phases/<NNN>/<NNN>-01-PLAN.md`, the phase number in three digits: phase 5 is `.planning/phases/005/005-01-PLAN.md`

## Execution Protocol

1. Load `REQUIREMENTS.md`, `ROADMAP.md`, and `CONTEXT.md` for `<phase>`.
2. Decompose work into atomic, dependency-ordered waves referencing exact verified paths.
3. Write the plan to exactly the path above before you call the tool. The tool reads no other file; if this one is missing, it writes a placeholder plan and uses that.
4. Use this format. Each task is one line; without `files:` or `verify:` the tool fills in `Cargo.toml` and `cargo check`.

   ```markdown
   # Phase 5: Plan

   ## Wave 1

   - [ ] `parser` Add the date parser | files: src/date.rs, tests/date.rs | verify: `cargo test date`

   ## Wave 2

   - [ ] `cli` Wire the parser into the command | files: src/main.rs | verify: `cargo test cli`
   ```

   Every task of a wave waits for all tasks of the wave before it. Start each title with a plain verb such as Add, Fix, Update, Test or Write. The tool refuses the whole plan if it finds no such verb in the first six words of a title, or if a file is `TBD`.
5. Call `vox_gsd_plan_phase` with `phase`. Check that it returns your tasks and not a placeholder.

## Verification & Exit Criteria

- Any `VoxDb` mutations persist CAS hashes via `ops_gsd` without inventing synthetic metrics.
- **Next GSD step:** `/gsd-execute-phase <N>`
