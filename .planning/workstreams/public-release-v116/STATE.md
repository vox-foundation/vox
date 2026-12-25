---
gsd_state_version: "1.0"
milestone: v11.6
milestone_name: First Public Release — Vox v0.7.0 Distribution
status: in_progress
last_updated: "2026-12-21T19:00:00.000Z"
last_activity: 2026-12-21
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
**Current focus:** Unblock a *complete* RC draft (core CLI archives + checksums), promote via `release-promote.yml`, then Phase `661` stable cut. Signing (659) and GPU smoke (660) remain optional/unsigned-first per 2026-12-11 decision.

## Current Position

Phase: 657 / 659–661 of 650-661
Plan: Infrastructure PRs #789, #800, #804, #805, #806, #807, #808, #810, #813, #815 merged on `main`
Status: In progress (`Cargo.toml` at `0.7.0`; tags through `v0.7.0-rc.5` exist but **no RC draft ever received core `vox`/`voxup` archives** — release-binaries publish skipped when macOS matrix jobs starved/cancelled; GUI/installers attached junk assets). Pipeline fix branch addresses max-parallel, deferred plugins, installer staging, nightly DMG, and `release-promote.yml`.
Last activity: 2026-12-21 — Diagnosed incomplete RCs; fixed release concurrency + promote path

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

- **Critical (fixed in flight):** release-binaries macOS runner starvation cancelled required matrix legs → publish skipped → RCs only have GUI/installer debris. Fix: `max-parallel: 6` + plugins `needs: build`.
- **Critical (fixed in flight):** release-installers attached cargo-deb internals / linuxdeploy helpers; now stages only `*.msi`/`*.deb`/brew tarball.
- **Critical (fixed in flight):** nightly-artifacts GUI DMG `hdiutil Resource busy` failed the run; nightly now skips DMG and publish no longer requires GUI success.
- Phase 650 nightlies still red on several scheduled suites (#583 Nightly, #585 Mutation, #731 GUI cross, #819 Artifacts historically); release path no longer waits on full green if owner documents blockers.
- User-only: Apple/Azure signing accounts, crates.io token, tap/bucket/winget tokens, NVIDIA GPU smoke, human `release-promote` click after complete draft.
- `gpu-smoke.vox` missing under `scripts/`; Phase 660.

## Deferred Items

Items acknowledged and deferred at milestone close, most recent first:

| Category | Item | Status | Deferred At | Milestone |
|----------|------|--------|-------------|-----------|
| *(none)* | | | | |

## Session Continuity

Last session: 2026-12-11 09:04
Stopped at: ROADMAP.md and STATE.md written; REQUIREMENTS.md traceability filled; awaiting orchestrator review
Resume file: None
