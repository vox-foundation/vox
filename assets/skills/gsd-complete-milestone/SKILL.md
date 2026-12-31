---
name: gsd-complete-milestone
description: "Archive a verified milestone cleanly into `.planning/milestones/`, update `PROJECT.md`, and prepare the next cycle."
license: MIT
metadata:
  author: open-gsd
  version: "1.0.0"
  vox-category: gsd-workflow
  vox-stage: "Milestone Completion"
---

# GSD Complete Milestone

> **Workflow Stage:** Milestone Completion  
> **CLI:** `vox gsd complete-milestone <version>`  
> **MCP:** `vox_gsd_complete_milestone`

## Objective

Archive a verified milestone cleanly into `.planning/milestones/`, update `PROJECT.md`, and prepare the next cycle.

## Artifacts Managed

- `.planning/milestones/<version>-summary.md`
- `.planning/PROJECT.md`
- `.planning/STATE.md`

## Execution Protocol

1. Check that `VERIFICATION.md` of every phase says `passed` and that every requirement in `REQUIREMENTS.md` is ticked. The tool checks neither. If one is open, stop and tell the user.
2. Call `vox_gsd_complete_milestone` with `version`. It marks the milestone completed and writes `.planning/milestones/<version>-summary.md` with only the date in it.
3. Add to that file what was delivered, the outcome of each requirement and what was left out. Do this after the tool call, which replaces the file.
4. Record in `.planning/PROJECT.md` and `.planning/STATE.md` that the milestone is finished. The tool changes neither.
5. Start the next milestone when the user is ready. While `STATE.md` still names the finished one, the next status call shows it as active again.

## Verification & Exit Criteria

- Any `VoxDb` mutations persist CAS hashes via `ops_gsd` without inventing synthetic metrics.
- **Next GSD step:** `/gsd-new-milestone`
