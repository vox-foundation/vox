---
gsd_state_version: "1.0"
milestone: v13.6
milestone_name: "Live End-to-End Chat & Orchestrator Harness Overhaul, Flight Recorder Observability & Multi-Model Empirical Proof"
current_phase: 774
current_phase_name: "Flight Recorder Observability & Hard $8.00 Spend Circuit Breaker"
status: in_progress
last_activity: 2026-12-31
progress:
  total_phases: 6
  completed_phases: 0
  total_plans: 6
  completed_plans: 0
  percent: 0
---

# Project State

## Project Reference

See: `.planning/PROJECT.md` (shared; `## Current Milestone` unchanged while workstream is active)  
Workstream: `live-chat-orchestrator-vetting-v136`  
Base Commit: `212705d23` (`feat/v13.5-axis-attention-oversight-gui`, stacked on `origin/main` `ea99a1be3`)  
Branch: `feat/v13.6-live-chat-orchestrator-harness`  
Target Isolation: `VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=live-chat-orchestrator-vetting-v136`

**Core value:** Every chat turn, CLI session, skill activation, context compaction/CAS recall, and background orchestrator task must demonstrably work end-to-end across real local Ollama and paid OpenRouter models (`<= $8.00` hard circuit breaker inside `$10.00` approved cap) with Flight Recorder telemetry and direct verbatim proof.

## Current Position

Phase: 774 (`Flight Recorder Observability & Hard $8.00 Spend Circuit Breaker`) — IN PROGRESS
Plan: 1 of 6 active
Status: Worktree initialized on `feat/v13.6-live-chat-orchestrator-harness` (`212705d23`).
Last activity: 2026-12-31 — Milestone `v13.6` initialized (`Phases 774–779`, `22` requirements).

## Decisions

- 2026-12-31, user: Approved up to `$10.00` OpenRouter spend plus local Ollama models to thoroughly vet and fix the orchestrator and chat engine with direct verbatim evidence inline.
- 2026-12-31: Enforce hard `$8.00` cumulative circuit breaker (`VOX_LIVE_SPEND_CAP_USD=8.00`) in `crates/vox-llm-egress/src/spend_guard.rs` backed by persistent JSONL ledger plus pre/post `https://openrouter.ai/api/v1/key` ground-truth usage checks.
- 2026-12-31: Zero new workspace crate edges and zero new MCP catalog tool names (`contracts/operations/catalog.v1.yaml` and `crates/vox-orchestrator-mcp/src/dispatch.rs` tool surface unchanged).

## Blockers and Concerns

- Never print raw API keys or `.env*` contents.
- Never run concurrent `cargo` commands; always isolate target dir under `target/ws-live-chat-orchestrator-vetting-v136`.

## Next Action

Implement Phase 774 (`spend_guard.rs` + `HarnessTurnReceiptV1` flight recorder).
