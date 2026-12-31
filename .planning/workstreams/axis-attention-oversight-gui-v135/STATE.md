---
gsd_state_version: "1.0"
milestone: v13.5
milestone_name: "Vox Axis Attention Inbox, Live Oversight/Calibrator Loop, REV-Task Review UX & v13.4 Hardening"
current_phase: 770
current_phase_name: "v13.4 Provenance, Calibrator Answer Delivery & Backend Residual Hardening"
status: ready_to_plan
last_activity: 2026-12-31
progress:
  total_phases: 4
  completed_phases: 0
  total_plans: 4
  completed_plans: 0
  percent: 0
---

# Project State

## Project Reference

See: `.planning/PROJECT.md` (shared; `## Current Milestone` unchanged while workstream is active)  
Workstream: `axis-attention-oversight-gui-v135`  
Base Commit: `ea99a1be3411aa67df7ab8a334df5194c5ea62c1` (`origin/main`, post-PR `#1022` `v13.4`)  
Branch: `feat/v13.5-axis-attention-oversight-gui`  
Target Isolation: `VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=axis-attention-oversight-gui-v135`

**Core value:** Operators can see, govern, and calibrate Vox's attention budget, `OversightLevel`, `REV-<task_id>` review gates, and automatic anti-pester continuations live in Vox Axis GUI with zero mock data, zero `FLOOR-04` bypasses, and zero merge conflicts with active `v13.2` worktrees.

## Current Position

Phase: 770 (`v13.4 Provenance, Calibrator Answer Delivery & Backend Residual Hardening`) — READY TO PLAN
Plan: 0 of 4 planned
Status: Milestone initialized cleanly off `origin/main` (`ea99a1be3`). Ready for Phase 770 planning/execution.
Last activity: 2026-12-31 — Milestone `v13.5` initialized (`Phases 770–773`, `15` requirements).

## Decisions

- 2026-12-31, user: Selected tight `v13.5` scope closing the `v13.4` operator/calibrator loop in Vox Axis GUI plus residual hardening (`IN-01..05`, `C3-2`, `C3-12`), skipping redundant domain research because `origin/main` was audited directly.
- 2026-12-31: Zero-conflict deconfliction from `v13.2` (`skills-mcp-reality-v132`): `v13.5` adds zero new MCP tool names to `contracts/operations/catalog.v1.yaml` or `crates/vox-orchestrator-mcp/src/dispatch.rs`, extending existing payloads (`vox_feedback_list`, `vox_resolve_feedback`, `vox_pending_approvals`, `vox_resolve_approval`, `vox_user_pref_set`, `vox_chat_message` `data.events`).
- 2026-12-31: Branch directly from `origin/main` (`ea99a1be3`) inside an isolated worktree to stay clean of diverged `wip/v104`-based branches (`v13.1`/`v13.3`) and sibling worktrees (`v13.2` `751-*`, `v13.0` `740-*`).

## Blockers and Concerns

- Keep `golden_turn` in `contracts/gui/turn-event-kinds.v1.json` unchanged when adding `"pester_auto_steered"`.
- Ensure all `vox-orchestrator-mcp` tests that expect human resolution pass `with_human_remote_operator` or `VOX_MCP_CALLER_ROLE=human` after tightening `refuse_agent_floor_resolution` (`C3-2`).
- Existing `NeedsYouSurface.tsx` contains hardcoded demo topology/KPIs and a fallback diff string — `INBOX-UI-01` removes them completely.

## Next Action

Plan & execute Phase 770 (`/gsd-plan-phase 770 --ws axis-attention-oversight-gui-v135`) or execute `v13.5` Phases `770–773` end-to-end in the clean worktree.
