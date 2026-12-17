---
gsd_state_version: "1.0"
milestone: v11.7
milestone_name: "Axis Harness: Honest Spoke Gates, Local-First Prediction & Any-Environment Spokes"
current_phase: 665
current_phase_name: Prediction in the Chat Composer
status: active
stopped_at: Completed Phase 664 (PRED-01..06); Phase 665 implemented pending Wave 2A integration; v11-vox-lang-4b-fw-r2 scored
last_updated: "2026-12-16T22:20:00.000Z"
last_activity: 2026-12-16
last_activity_desc: "PRED-01..06 verified, D-664-floor recorded, v11-vox-lang-4b-fw-r2 VUV results logged, Phase 665 marked implemented (Wave 2A)"
state_head: 3689334a0efa816b58cfd69cfaca4442ec948238
progress:
  total_phases: 8
  completed_phases: 4
  total_plans: 24
  completed_plans: 24
---

# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-12-11)
Workstream: `axis-harness-spokes-autocomplete-v117` (`.planning/workstreams/axis-harness-spokes-autocomplete-v117/`)

**Core value:** Every MENS spoke verdict is honest and reproducible (relative to its own base, hash-bound, never tuned after the fact), Axis predicts the user's next message locally, and the harness gains the spokes it needs to work in any development environment, with three diagnosed attempts per spoke cell before giving up.
**Current focus:** Phase 665 implemented (Wave 2A integration) following Phase 662, 663, and 664 completion; next: Phase 666 (Predict Spoke).

## Current Position

Phase: 665 of 662-669 (Prediction in the Chat Composer)
Plan: Wave 2A implemented
Status: Phases 662, 663, 664 complete; Phase 665 marked implemented (Wave 2A)
Last activity: 2026-12-16 — PRED-01..06 ticked, `D-664-floor` recorded, `v11-vox-lang-4b-fw-r2` scored results recorded

Progress: [█████░░░░░] 50%

## Performance Metrics

**Velocity:**
- Total plans completed: 3
- Average duration: -
- Total execution time: 0.0 hours

**By Phase:**

| Phase | Plans | Total | Avg/Plan |
|-------|-------|-------|----------|
| - | - | - | - |

*Updated after each plan completion*
**Per-Plan Metrics:**

| Plan | Duration | Tasks | Files |
|------|----------|-------|-------|
| Phase 662 P04 | 70min | 3 tasks | 45 files |
| Phase 662 P05 | 150min | 3 tasks | 23 files |
| Phase 662 P06 | 140min | 2 tasks | 7 files |
| Phase 662 P07 | 75min | 2 tasks | 7 files |
| Phase 662 P08 | 70min | 3 tasks | 10 files |
| Phase 664 P01 | 10h | 3 tasks | 19 files |
| Phase 664 P02 | about 3 h | 3 tasks | 9 files |
| Phase 664 P03 | about 70 min | 3 tasks | 9 files |
| Phase 664 P04 | about 4 h | 3 tasks | 24 files |
| Phase 664 P07 | ~9h wall (context-compacted) | 3 tasks | 36 files |
| Phase 664 P08 | long | 3 tasks | 29 files |
| Phase 664 P09 | long | 3 tasks | 12 files |

## Accumulated Context

### Decisions

Decisions are logged in PROJECT.md Key Decisions table.
Recent decisions affecting current work:

- [User D-1]: Re-gates of existing adapters and capped/incomplete runs do not consume any of a cell's 3 attempts; only completed training runs do (LEDG-03).
- [User D-2]: Frozen base baselines are tracked in git under `contracts/mens/frozen-baselines/` (~1.5 MB), not an HF dataset (GATE-05).
- [User]: Build order fixed: gate honesty (no training) -> attempt ledger + scorecard -> prediction engine (parallel with the ledger) -> prediction UI -> Predict -> Shell & environment -> Polyglot -> Router last.
- [User]: Give-up rule: 3 diagnosed attempts per spoke cell (spoke × size); abandon after 3 or a capacity-limit diagnosis; every attempt keeps a receipt.
- [Roadmap]: Token streaming in `vox mens serve` and `/metrics` TTFT shipped in commit 273e15da6; prediction phases consume them, Spike S2 is resolved.
- [Roadmap]: An abandoned spoke cell closes its requirement as "Abandoned (receipts attached)", never as complete.
- [662-01]: Relative verdicts are written only to `gate_receipt.<spoke>.json`. 662-03 completed `judge` (full precedence), so a `--spoke` PASS now applies the side-suite, guard, tag and aggregate rules.
- [662-03]: A suite whose prompt layout, decode or scorer differs is left unpaired (INCONCLUSIVE, never FAIL); an unpaired side suite counts as p = 1 in the Holm family.
- [662-03]: `lint_receipt` needs `policy_commit` and `policy_commit_unix` (plan 05 must write them); nothing calls `gate_state_bound` or `lint_policy_value` in production yet (plans 04 and 05).
- [Research]: Intent is `SelectionIntent::chat_predict()`; `ide_autocomplete()` stays reserved for deferred editor FIM. No new crates; do not grow `select.rs`, `check_run.rs`, `eval_spoke.rs`, `Loquela.tsx`, `MensTrainingView.tsx`.
- [Phase 662]: 662-04: base pin from card cross-checked with training_manifest; spoke with no eval_gate is not gated; empty legacy bound is {}
- [Phase 662]: 662-04: gate_policy, frozen_baselines, gate_flag moved under the mens feature (mens gains dep:vox-eval); no new crate edge
- [Phase 662]: 662-05: spoke with no eval_gate is not gated; leakage only softens PASS; rust can never read passed (80 items), so rust staging fixtures use the harness spoke
- [Phase 662]: 662-06: condense registration reads the gate from the run directory and refuses anything but passed; gate-status markdown shows every cell with the recomputed state; bound-receipt fixtures are shared via vox-orchestrator test-support (no new crate edge)
- [Phase 662]: 662-07: Axis badge is one text badge from MensRunReportsDto.gate_flag; malformed data reads unknown; MensTrainingView.tsx grew by two lines; vox-gui gets fixtures through vox-orchestrator test-support, no new crate edge
- [Phase 662]: 662-08: v99 harness re-gate batch: 0.8B/2B/4B/9B pass, 27B fails on a Holm-significant agent_episodes regression; exit codes 0,0,0,0,1 as predicted; reproduces from tracked data
- [Phase 664]: S1 on Apple M5 Max: dedicated engine, 2 prefix-cache slots, live p95 budget 280 ms, turn-end 1388 ms (run 2 committed; run 1 had one invalid cell)
- [Phase 664]: required_param is a soft score bonus, never a filter; the engine re-checks the predict tag on the selected spec
- [Phase 664]: 664-03: cloud is unrepresentable without a CloudGrant (flag off, privacy not any or live_ghost deny it); the local attempt is reduced to predict-tagged loopback models; an empty endpoint key resolves through the S1 verdict (dedicated default)
- [Phase 664]: 664-04: prediction tools are exempt from every generic capture path (canary sweep with a positive control); the engine verifies the served model on loopback before any request, a mismatch never falls through to cloud; the production gate and tier hooks stay closed until plans 06 and 07
- [Phase 664]: `PRED-04` cancel boundary clarified: multi-token 256-tok client disconnect increments `stop_cancelled`; single-line `<50ms` completions hit `eos` before socket drop.
- [Phase 664 / D-664-floor]: 15pp margin over echo baseline required for default-ON in Phase 665 UI (`reply_chips` 43.3% vs 16.7% echo = +26.7pp passes; `next_prompt` and `live_ghost` at +6.7pp stay off by default).
- [Phase 665]: Marked implemented (Wave 2A landing chat-composer prediction UI on top of shared `GhostTextOverlay` / `useGhostRequest` / `isGhostAcceptKey` primitives).
- [VoxLang VUV Eval]: 4B `v11-vox-lang-4b-fw-r2` scored results (`bento_fw.jsonl`: 1109 rows): `vuv_v2_bench` 49/64 = 76.6%, `vuv_v2_heldout` 14/24 = 58.3%.

### Pending Todos

None yet.

### Blockers/Concerns

- Spikes to run first in their phases: S3 (Phase 662, re-gate v99 item files, `--no-hf-sync`), S1 (Phase 664, TTFT on Metal/CUDA/CPU), S4 (Phase 665, Loquela ghost mount point).
- Plan-time unknown (Phase 662): whether serve/`vox-orchestrator` can read `vox-populi::spoke_gate_rows` without a new crate edge (`exceptions` entries are user-authorized only).
- Installed `vox-ml-cli` binary is from a different commit than the checkout; gate runs must use a fresh binary built through the build broker.
- Predict training data source, volume and licensing are unverified (Phase 666).
- Router exploration logging starts in Phase 666 (D-4).
- Hosted macOS/Windows cells for the shell spoke: cost and feasibility under the 30/180-minute caps (Phase 667).
- Real CLI gates in the v117 worktree read INCONCLUSIVE until mens/data/vuv_v2_bench/items.v1.jsonl exists (merge origin/main); plans 06-08 depend on it

## Deferred Items

Items acknowledged and deferred at milestone close, most recent first:

| Category | Item | Status | Deferred At | Milestone |
|----------|------|--------|-------------|-----------|
| *(none)* | | | | |

## Session Continuity

Last session: 2026-12-12T12:30:00.000Z
Stopped at: Completed 664-09-PLAN.md
Resume file: None
