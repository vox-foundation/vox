---
name: gsd-debug
description: "Systematic root-cause debugging with persistent hypothesis tracking across context resets."
license: MIT
metadata:
  author: open-gsd
  version: "1.0.0"
  vox-category: gsd-workflow
  vox-stage: "Diagnostics"
---

# GSD Debug

> **Workflow Stage:** Diagnostics  
> **MCP:** `vox_gsd_store_document`

## Objective

Systematic root-cause debugging with persistent hypothesis tracking across context resets.

## Artifacts Managed

- `.planning/phases/<NNN>/DEBUG.md` when the failure belongs to a phase (three digits, such as `005`)
- `.planning/DEBUG.md` when it does not

## Execution Protocol

1. Reproduce the exact failure deterministically and record observed output in `DEBUG.md`.
2. Form one falsifiable hypothesis at a time; inspect code and state directly.
3. Write a regression test capturing the root bug before applying the minimal fix.
4. Verify full recovery and update `DEBUG.md` resolution notes.
5. Save `DEBUG.md` with `vox_gsd_store_document` (`rel_path`, `content`), which replaces the file: pass the full text. Leave `phase` out when there is none.

## Verification & Exit Criteria

- Any `VoxDb` mutations persist CAS hashes via `ops_gsd` without inventing synthetic metrics.
- **Next GSD step:** `/gsd-verify-work <N>` when the failure belongs to a phase
