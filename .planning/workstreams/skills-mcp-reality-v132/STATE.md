---
gsd_state_version: "1.0"
milestone: v13.2
current_phase: 751
current_phase_name: Proof harness, shipping and skill audit
status: executing
last_updated: "2026-12-30T11:33:51.457Z"
last_activity: 2026-12-30
state_head: 0f8c4dc056da0dabab4b9654275c162b855612bd
progress:
  total_phases: 6
  completed_phases: 0
  total_plans: 8
  completed_plans: 0
  percent: 0
milestone_name: Skills and MCP that actually run
---

# Project State

## Project Reference

See: `.planning/PROJECT.md` (shared; not changed by this workstream)
Workstream: `skills-mcp-reality-v132`

**Core value:** A user can add a skill or an MCP server from anywhere, the model is offered it, uses it under the user's permissions, and Vox can show that it happened.

## Current Position

Phase: 751 (Proof harness, shipping and skill audit) — EXECUTING
Plan: 751-01 and 751-02 built, reviewed and in draft PRs, not merged. 0 of 8 merged
Status: wave 1 waits for hosted CI (751-01) and the user's merge decision (vox-foundation/vox#993 for 751-02, vox-foundation/vox#996 for 751-01). Open for the user: D-09 (skill keep, fix or drop)
Last activity: 2026-12-30. Wave 1 pushed.

## Decisions

- 2026-12-30, user: milestone approved, including the change that a Rule-of-Two conflict on an external MCP call asks the user instead of refusing (MCP-03).
- 2026-12-30, user: v12.6 code is not ported unless a requirement here needs it.
- 2026-12-30, user: no cross-model second opinion on the milestone. Replaced the same day for Phase 751: Codex reviews the plans, and doubt-driven review continues through execution.
- 2026-12-30, user: releases include `vox-orchestrator-d` (D-03; plans 751-05 and 751-07).
- 2026-12-30, user: `vox_list_mcp_servers` is classed `network`, not `writes_files`; the Rule of Two check is unchanged. It was refused on every call before, so chat never reached a configured external server.
- 2026-12-30: `vox mcp` is classed as a long-lived daemon, so the GUI form does not run it. Its GUI coverage exemption is removed.

## Blockers and Concerns

- Findings come from reading `main` and trying three local `vox` binaries. The chat and external-server paths have not been run live; Phase 751 exists to do that.
- Phase 754 must settle, before real external calls: configured servers start without a prompt, and `vox_list_mcp_servers` accepts `prefixed_tools` (replaces the discovered tool list) and `refresh` (restarts the servers).
- v13.1 Phases 746-748 edit the same dispatch, catalog and schema files.
- The user must approve the brPrompts repository change (753) and a model and spending limit (756).

## Next Action

Merge vox-foundation/vox#993 and #996 once the user agrees, then wave 2: `/gsd-execute-phase 751 --ws skills-mcp-reality-v132` (751-03, 751-04).
