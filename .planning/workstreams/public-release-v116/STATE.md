---
gsd_state_version: "1.0"
milestone: v11.6
milestone_name: First Public Release — Vox v0.7.0 Distribution
status: in_progress
last_updated: "2026-12-16T22:20:00.000Z"
last_activity: 2026-12-16
progress:
  total_phases: 12
  completed_phases: 6
  total_plans: 0
  completed_plans: 0
  percent: 50
---

# Project State

## Project Reference

See: .planning/PROJECT.md (updated 2026-12-11)
Workstream: `public-release-v116` (`.planning/workstreams/public-release-v116/`)

**Core value:** Anyone can install a published, verifiable Vox build (any tier/ML variant, any version) from GitHub, cargo, or voxlang.org, proven by a live install and never by a workflow that merely exists.
**Current focus:** Release pipeline, RC tags (`v0.7.0-rc.1`..`v0.7.0-rc.4`), and distribution channel workflows (Phases `651–656`, `658` workflows) landed on `main`; remaining work is Phase `650` nightly triage, Phase `657` site release-trigger verification, Phase `659` signing (account-gated), Phase `660` NVIDIA GPU smoke, and Phase `661` stable `v0.7.0` cut.

## Current Position

Phase: 657 / 659–661 of 650-661
Plan: Infrastructure PRs #789, #800, #804, #805, #806, #807, #808, #810, #813, #815 merged on `main`
Status: In progress (`Cargo.toml` at `0.7.0`; tags `v0.7.0-rc.1`, `v0.7.0-rc.2`, `v0.7.0-rc.4` cut; signing/GPU-smoke/stable cut pending)
Last activity: 2026-12-16 — Reconciled `v11.6` state and roadmap against landed release workflows and RC tags (`v0.7.0-rc.4`, PR #815)

Progress: [█████░░░░░] 50%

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
