# Phase 664: Local-First Prediction Engine - Context

**Gathered:** 2026-12-11
**Status:** Ready for planning
**Mode:** `--auto` (recommended defaults; research in `664-RESEARCH.md` is binding for facts, line refs and the proposed 7-plan split)

<domain>
## Phase Boundary

Axis can request `next_prompt`, `live_ghost` or `reply_chips` predictions through `SelectionIntent::chat_predict()` and `vox_actor_runtime::llm`, exposed as MCP `vox_predict_complete` and a Tauri command. Local by default, tier chosen by measured TTFT, cloud fallback off by default and separate from chat consent, newest-request-wins cancellation, counts-only telemetry, offline per-kind quality recorded before any kind can be enabled. Out of scope: composer UI (Phase 665), editor FIM, retraining.
</domain>

<decisions>
## Implementation Decisions (auto-resolved owner questions from research)

- **D-664-1 Engine sharing.** Plans keep the serve endpoint a parameter. Spike S1 numbers decide shared vs dedicated; default is dedicated until S1 says otherwise. **Reversibility:** reversible.
- **D-664-2 Frozen prediction set.** Synthetic, reviewed pairs only (no real session text), committed under `contracts/` with provenance. This set family is reused by PSPK-01 (Phase 666), so its schema must be spoke-agnostic. **Reversibility:** costly (inherited by 666).
- **D-664-3 Enable floor.** Record-only per PRED-06: a kind is enableable once a per-kind offline result file exists and validates. The result also records a last-message-echo baseline for comparison, but no minimum score is enforced yet. The gate fails closed when the file is missing, stale against the model/set hash, or unparseable.
- **D-664-4 Live budget.** `local-live` gates on measured p95 TTFT (not p50). Thresholds are set from Spike S1 data and written into a tracked config; research figures (150 ms live, about 1 s turn-end) are placeholders until S1. A host with no measurement gets `off` or `local-turn-end`, never `local-live`.
- **D-664-5 Config key.** Flat `VOX_PREDICT_CLOUD_FALLBACK` (Bool, default false) in `LLM_CONFIG_KEYS`. Do not read `VOX_CLOUD_FALLBACK_POLICY`.
- **D-664-6 CUDA and CPU.** Spike S1 runs on Metal here. CUDA and CPU stay `unmeasured` and never receive `local-live`. S1's bench tool must be runnable on the NVIDIA box later (owner optional step).
- **D-664-7 Cloud scope.** With the flag on, cloud serves only `next_prompt` and `reply_chips`, never `live_ghost`. Cloud route is constructible only with a typed `CloudGrant`; with the flag off the engine selects `CandidateScope::LocalOnly` and checks the resolved host is loopback.
- **D-664-8 Receipt location.** S1 receipt goes under `contracts/reports/` (the `mens/runs/` path is gitignored), with hardware id.
- **D-664-9 Cancellation.** Client-side newest-wins plus backend hardening (select on stream close, skip closed queued requests, latest-wins registry keyed by session+kind). A short deadline arm for the new tool in `deadline_for_tool`.
- **D-664-10 Pre-existing gap.** Phase 663's `mens_cell_scorecard` lacks a row in `contracts/gui/command-backends.v1.yaml`; fix it in the final plan alongside the new `predict` row.
- **D-664-11 Plans.** Follow the research split, strictly sequential: 01 S1 TTFT bench + Metal receipt; 02 selector (`chat_predict()`, generic `required_param`, `"predict"` key, `register_predict_local_candidate`); 03 privacy core (config key, route type, context builder, egress tests first); 04 engine + MCP tool + cancel hardening; 05 latency tier + counts-only telemetry; 06 offline eval set + per-kind result + gate; 07 Tauri commands, contracts, command-backends rows, gate sweep.
- Standing rules: no new crate edge (never touch crate-edges allow-list), cargo only `-p` and backgrounded, tests first for new pub fn, never `--no-verify`, no `<macos-home>/` in tracked files, rebuilding stale installed binaries is done in the background via the build broker.
</decisions>

<canonical_refs>
- `664-RESEARCH.md` (all file paths and line refs)
- Workstream ROADMAP.md Phase 664, REQUIREMENTS.md PRED-01..06
</canonical_refs>

<deferred>
- Composer UI (665), editor FIM, CUDA/CPU measurements, a minimum quality floor.
</deferred>
