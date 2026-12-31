---
name: gsd-health
description: "Find out which of the four main `.planning/` files are missing, and restore them."
license: MIT
metadata:
  author: open-gsd
  version: "1.0.0"
  vox-category: gsd-workflow
  vox-stage: "Maintenance"
---

# GSD Health

> **Workflow Stage:** Maintenance  
> **CLI:** `vox gsd health`  
> **MCP:** `vox_gsd_status`

## Objective

Find out which of the four main `.planning/` files are missing, and restore them.

## Artifacts Managed

- `.planning/PROJECT.md`
- `.planning/ROADMAP.md`
- `.planning/REQUIREMENTS.md`
- `.planning/STATE.md`

## Execution Protocol

1. Run `vox gsd health`, or read `health` in the result of `vox_gsd_status`. It only checks that the four files above exist. It does not check their format, the links between phases or stored copies, so read the files yourself when something else seems wrong.
2. For a missing file, look for an earlier copy first: in version control, then in `.planning/milestones/replaced-plan-*/`, where Vox keeps the files of a plan that a new milestone replaced. Put back the copy that belongs to the current milestone.
3. If there is no copy, write the file from what the other files say, and tell the user which parts you had to work out. `PROJECT.md` holds the purpose and limits of the project, so ask the user for them.
4. Use `/gsd-new-milestone` only when there is no plan at all. It moves an existing one out of the way.
5. Run the check again.

## Verification & Exit Criteria

- Any `VoxDb` mutations persist CAS hashes via `ops_gsd` without inventing synthetic metrics.
- **Next GSD step:** `/gsd-progress`
