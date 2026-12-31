---
name: gsd-execute-phase
description: "Execute all plans in a phase with dependency-aware wave parallelization and post-wave verification."
license: MIT
metadata:
  author: open-gsd
  version: "1.0.0"
  vox-category: gsd-workflow
  vox-stage: "Phase Execution"
---

# GSD Execute Phase

> **Workflow Stage:** Phase Execution  
> **CLI:** `vox gsd execute-phase <phase>`  
> **MCP:** `vox_gsd_execute_phase`

## Objective

Execute all plans in a phase with dependency-aware wave parallelization and post-wave verification.

## Artifacts Managed

- `.planning/phases/<NNN>/<NNN>-01-SUMMARY.md` (three digits, such as `005`)
- `.planning/STATE.md`

## Execution Protocol

1. Check that `.planning/phases/<NNN>/<NNN>-01-PLAN.md` exists. Without it the tool in step 2 writes a placeholder plan and hands that out; run `/gsd-plan-phase <N>` instead.
2. Call `vox_gsd_execute_phase` with `phase` first. It marks the phase as started and returns its tasks (`nodes`), each with its files, its check and the tasks it depends on.
3. Do the tasks wave by wave. Tasks of one wave may run in parallel only when their files do not overlap.
4. Run the check of each task, and the compile, lint and test gates for the touched code, at the end of every wave before you start the next one.
5. Write what was done and the real check output into `<NNN>-01-SUMMARY.md` without fabricated claims, and update `.planning/STATE.md`.

## Verification & Exit Criteria

- Any `VoxDb` mutations persist CAS hashes via `ops_gsd` without inventing synthetic metrics.
- **Next GSD step:** `/gsd-verify-work <N>`
