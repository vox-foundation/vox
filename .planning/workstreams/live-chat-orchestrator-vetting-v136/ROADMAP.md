# Roadmap — Milestone `v13.6`

**Milestone:** Live End-to-End Chat & Orchestrator Harness Overhaul, Flight Recorder Observability & Multi-Model Empirical Proof  
**Workstream:** `live-chat-orchestrator-vetting-v136`  
**Phase Range:** `774–779` (`6` phases, `22/22` requirements mapped)  
**Base:** `212705d23` (`feat/v13.5-axis-attention-oversight-gui`)  
**Target Isolation:** `VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=live-chat-orchestrator-vetting-v136`

## Phase Summary

| Phase | Mode | Status | Goal | Requirements |
|---|---|---|---|---|
| **774** | `[SEQUENTIAL]` | Complete | `LiveSpendLedger` `$8.00` circuit breaker + `HarnessTurnReceiptV1` flight recorder | `OBS-01..04` |
| **775** | `[SEQUENTIAL]` | Complete | Fix `canonicalize_prompt`, enforce `mode`/`dry_run`, Ollama capability discovery, full-harness `vox chat` CLI + `trace` | `CHAT-ENG-01..04` |
| **776** | `[SEQUENTIAL]` | Complete | Per-turn `active_skill_id` isolation, pin `vox_skill_use`, real `SKILL.md` in `AiTaskProcessor` | `SKILL-01..03` |
| **777** | `[SEQUENTIAL]` | Complete | Per-session compaction strategy, post-route re-compaction, `[ARCHIVED TURN HANDLES]`, auto-pin `vox_context_fetch` | `CTX-01..03` |
| **778** | `[SEQUENTIAL]` | Complete | Structured tool-calling `AiTaskProcessor` + chat <-> task completion handback | `TASK-01..03` |
| **779** | `[SEQUENTIAL]` | Complete | Live Ollama + OpenRouter (`<= $8.00`) 5-scenario gauntlet, spend reconciliation, `code-reviewer`, `clippy -D warnings` | `LIVE-VET-01..05` |
