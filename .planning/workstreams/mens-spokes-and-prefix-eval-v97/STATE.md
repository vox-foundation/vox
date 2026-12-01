---
gsd_state_version: "1.0"
milestone: v9.7
milestone_name: "Multi-Spoke QLoRA Training, Live Spoke Gates & Hybrid Prefix-KV Eval Acceleration"
workstream: mens-spokes-and-prefix-eval-v97
current_phase: 575
current_phase_name: "Non-Clobbering Multi-Spoke HF Hub Sync, Docs Parity & Closure"
status: ready_to_plan
last_updated: "2026-12-01T23:47:00Z"
last_activity: "2026-12-01 — Completed Phase 574 (RUST-01..04: trained & gated 4B & 9B rust spokes on 40-item rust_bench; blocking McNemar gate prevented shipping regressions and documented corpus diagnosis); Phase 575 ready."
progress:
  total_phases: 6
  completed_phases: 5
  total_plans: 21
  completed_plans: 21
---

# Project State: mens-spokes-and-prefix-eval-v97 (Milestone v9.7)

## Project Reference

See: `.planning/workstreams/mens-spokes-and-prefix-eval-v97/REQUIREMENTS.md` (defined 2026-11-30)

**Core value:** Accelerate MENS evaluation across hybrid Gated-DeltaNet + full-attention models with bit-exact shared-prefix state caching and full timing/funnel telemetry, then train, behaviorally gate, and non-destructively publish `rust` and `harness`/tool QLoRA spokes backed by paired before/after evidence.
**Current focus:** Phase 570 — Hybrid Prefix-KV + DeltaNet Eval Cache, Wire Timing & Failure Funnel

## Current Position

Phase: 570 of 575 (`1` of `6` in Milestone `v9.7`: Hybrid Prefix-KV + DeltaNet Eval Cache, Wire Timing & Failure Funnel)
Plan: `0` of `TBD` in current phase
Status: Ready to plan
Last activity: 2026-12-01 — Initialized `ROADMAP.md`, `STATE.md`, and `state.json` for Milestone `v9.7` (`Phases 570–575`, `24/24` requirements mapped).

Progress: `[████████░░] 83%`

## Phase Checklist (`Phases 570–575`)

- [x] **Phase 570:** Hybrid Prefix-KV + DeltaNet Eval Cache, Wire Timing & Failure Funnel (`CACHE-01..04`)
- [x] **Phase 571:** Truthful 3-Axis Stamping, XML/JSON Tool-Call Parity & Live Spoke Gate Engine (`SPOKE-01..04`)
- [x] **Phase 572:** Curated `rust` & `harness`/Tool Spoke Corpora & Base Baselines (`DATA-01..04`)
- [x] **Phase 573:** `harness` Mono vs. Decomposed Bake-Off, Challenger Bases & Embedder Wire-Up (`HARN-01..04`)
- [x] **Phase 574:** `rust` Authoring Spoke Training (`4B` & `9B`) & Compile/Test Gate (`RUST-01..04`)
- [ ] **Phase 575:** Non-Clobbering Multi-Spoke HF Hub Sync, Docs Parity & Closure (`SYNC-01..04`)

## Accumulated Context

### Key Architectural Decisions & Guards

- **Zero New Dependencies / `ML_BACKEND_REVISION = 4`:** Timing & prefix-cache hit fields ride additively via `#[serde(default)]` inside `generate_from_json`; `ItemCheckpoint` BLAKE3 inputs (`febfd976...`) and `eval-gates-ladder.yaml` (`policy_blake3`) remain untouched.
- **Hybrid Prefix Snapshot Invariants:** Narrow `[0..prefix_len]` `FullKvCache` slices into fresh per-call decode buffers (`slice_set`, zero `Arc<Storage>` aliasing), clone detached `LinearStateCache`, and snap `prefix_len = (lcp.min(prompt_len - 1) / 64) * 64` to `DELTANET_CHUNK_SIZE = 64`.
- **Metal 1-GPU Discipline:** Strictly `1` GPU process at a time on Apple Silicon unified memory; verify `pgrep -fl vox-ml-cli` is empty before any `cargo build --release` to avoid `SIGBUS`.
- **Root-Safe Multi-Spoke Hub Layout:** Non-`vox-lang` spokes stage/pull strictly under `spokes/<spoke>/` (`distribute_merged = false`, `spoke-<sp>-v<N>` tags) or dedicated challenger slugs (`vox-mens-mimo-v2.6-9b`, `vox-mens-frognano-4b`) with mandatory MIT `NOTICE.md` attribution when `attribution_required == true`.

### Pending Todos

None yet.

### Blockers / Concerns

None. Phases `570`, `571`, `572`, and `575` have line-level blueprints in `research/{ARCHITECTURE,PITFALLS}.md`; Phases `573` and `574` branch empirically on live `agent_episodes` and `rust_bench` gate scores.

## Session Continuity

Last session: 2026-12-01T00:02:00Z
Stopped at: Roadmap creation complete (`Phases 570–575`); ready for `/gsd-plan-phase 570`.
Resume file: None
