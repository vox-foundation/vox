---
name: gsd-verify-work
description: "Validate built features against phase requirements and UAT criteria before marking a phase complete."
license: MIT
metadata:
  author: open-gsd
  version: "1.0.0"
  vox-category: gsd-workflow
  vox-stage: "Phase Verification"
---

# GSD Verify Work

> **Workflow Stage:** Phase Verification  
> **CLI:** `vox gsd verify-work <phase> [--passed] [--evidence "<text>"]` (without `--passed` the phase is recorded as failed)  
> **MCP:** `vox_gsd_verify_work`

## Objective

Validate built features against phase requirements and UAT criteria before marking a phase complete.

## Artifacts Managed

- `.planning/phases/<NNN>/VERIFICATION.md` (three digits, such as `005`)
- `.planning/REQUIREMENTS.md`

## Execution Protocol

1. Re-run unit, integration, guard, and UI/E2E tests covering every requirement ID in `<phase>`.
2. Check requirements coverage row-by-row with file paths and command output evidence.
3. Record the result with `vox_gsd_verify_work`. Always pass `passed`: `true` only when every requirement of the phase holds, otherwise `false`. Pass the full findings as `evidence`, because the tool replaces `VERIFICATION.md` with that text.
4. Only if the phase passed, tick its requirements in `.planning/REQUIREMENTS.md` and its line in `ROADMAP.md`. Vox reads the state of a phase from `ROADMAP.md` at every status call.

## Verification & Exit Criteria

- Any `VoxDb` mutations persist CAS hashes via `ops_gsd` without inventing synthetic metrics.
- **Next GSD step:** `/gsd-progress` or `/gsd-complete-milestone`
