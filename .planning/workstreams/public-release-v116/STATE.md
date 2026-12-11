---
gsd_state_version: "1.0"
milestone: v11.6
milestone_name: First Public Release — Vox v0.7.0 Distribution
status: planning
last_updated: "2026-12-11T09:04:28.000Z"
last_activity: 2026-12-11
progress:
  total_phases: 12
  completed_phases: 0
  total_plans: 0
  completed_plans: 0
  percent: 0
---

# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-12-11)
Workstream: `public-release-v116` (`.planning/workstreams/public-release-v116/`)

**Core value:** Anyone can install a published, verifiable Vox build (any tier/ML variant, any version) from GitHub, cargo, or voxlang.org, proven by a live install and never by a workflow that merely exists.
**Current focus:** Phase 650 (Nightlies Green), with Phase 651 (Tag Namespace & Release-Trigger Safety) allowed to land in parallel.

## Current Position

Phase: 650 of 650-661 (Nightlies Green)
Plan: 0 of TBD in current phase
Status: Ready to plan
Last activity: 2026-12-11 — Roadmap created (12 phases, 43/43 requirements mapped)

Progress: [░░░░░░░░░░] 0%

## Performance Metrics

**Velocity:**
- Total plans completed: 0
- Average duration: -
- Total execution time: 0.0 hours

**By Phase:**

| Phase | Plans | Total | Avg/Plan |
|-------|-------|-------|----------|
| - | - | - | - |

*Updated after each plan completion*

## Accumulated Context

### Decisions

Decisions are logged in PROJECT.md Key Decisions table.
Recent decisions affecting current work:

- [Roadmap]: User priority 2026-12-11 is an UNSIGNED release on GitHub plus cargo install first; signing (Phase 659) and GPU smoke (Phase 660) land late and never block the unsigned `v0.7.0-rc.1` (Phase 655).
- [Roadmap]: First public version is `v0.7.0`; old `v0.6.0`, `v0.6.0-rc.4748`, `v0.0.0-test` tags stay untouched on origin.
- [Roadmap]: Phase 651 (tag safety) must merge before ANY milestone completion, including closing v11.6; GSD tooling must emit `milestone-vX.Y`.
- [Roadmap]: crates.io is not a standalone phase; the stable-only publish (CARGO-03) and winget PR (CHAN-03) close in Phase 661 after rehearsal in Phases 654 and 656.
- [Roadmap]: Phase 661 depends on Phase 659 (SIGN-03 hard-fails unsigned stable) unless the user records an explicit decision to cut unsigned.
- [Research]: Build all Linux artifacts in `ubuntu:22.04` (CUDA in `nvidia/cuda` devel); human clicks Publish on the CI-assembled draft; nightlies stamp `0.X.0-nightly.YYYYMMDD` via `ssot_probe` in a throwaway checkout.

### Pending Todos

None yet.

### Blockers/Concerns

- Parallel session is fixing the failing nightlies (#750, #747, #737, #732, #731, #585, #583); Phase 650 verifies and closes them.
- User-only, long lead time: Apple Developer enrollment, Azure Artifact Signing identity validation (individual validation is US/Canada only), crates.io owner team and token, tap/bucket repos and tokens, winget fork and PAT, NVIDIA machine for GPU smoke.
- Open decisions: Intel macOS scope (before Phase 653), plugin-compat policy (before Phase 652), Homebrew formula name `vox` vs `voxlang`, immutable-releases setting (before Phase 655).
- `gpu-smoke.vox` was not found under `scripts/`; Phase 660 must locate or author it.
- `../voxlang.org` sync mechanism not found in this repo; Phase 657 research.

## Deferred Items

Items acknowledged and deferred at milestone close, most recent first:

| Category | Item | Status | Deferred At | Milestone |
|----------|------|--------|-------------|-----------|
| *(none)* | | | | |

## Session Continuity

Last session: 2026-12-11 09:04
Stopped at: ROADMAP.md and STATE.md written; REQUIREMENTS.md traceability filled; awaiting orchestrator review
Resume file: None
