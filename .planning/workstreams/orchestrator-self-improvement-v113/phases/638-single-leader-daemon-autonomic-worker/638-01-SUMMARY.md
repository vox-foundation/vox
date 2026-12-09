---
phase: 638-single-leader-daemon-autonomic-worker
plan: "01"
subsystem: orchestrator-daemon-autonomics
tags: [daemon, lease-lock, telemetry-drain, helios-sync, micro-canary, air-gap]
requires: [635-dogfood-and-wire-correctness, 636-single-selection-funnel-and-socrates-unification, 637-universal-facade-telemetry-and-runtime-failover]
provides:
  - "Single-leader filesystem lease lock (`~/.vox/locks/autonomic-worker.lock`) with crash recovery and mutual exclusion across processes"
  - "Periodic background telemetry OTLP spool drain (15m interval) with strict privacy and remote upload gating"
  - "Periodic signed `CommunityIntelligenceBundleV1` refresh (6h interval or <1h to expiry) gated by `background_telemetry_egress_allowed`"
  - "Budget-capped micro-shadow canary scheduling (`<= $0.02/day`, `$0.00` in `Free` or `local_only`, `route_profile = \"canary\"`)"
  - "8-case Wilson-CI evaluation on shadowed candidates via `adaptation::bench_queue`"
  - "Hermetic unit tests validating lock mutual exclusion, air-gap zero egress, and bundle expiry refresh"
affects:
  - crates/vox-orchestrator/src/orch_daemon/autonomic_worker.rs
  - crates/vox-orchestrator/src/orch_daemon/mod.rs
tech-stack:
  added: []
  patterns:
    - "File-based lease lock mutual exclusion (`AutonomicLeaseLock`) with heartbeat updates and stale crash detection"
    - "Air-gap safety gating (`background_telemetry_egress_allowed`) combining environment privacy, config flags, and remote upload permissions"
    - "Micro-shadow canary scheduling with hard daily budget bounds and Wilson confidence interval scoring"
key-files:
  created: []
  modified:
    - crates/vox-orchestrator/src/orch_daemon/autonomic_worker.rs
key-decisions:
  - "Enforced single-leader lease locks at `~/.vox/locks/autonomic-worker.lock` to prevent concurrent background maintenance across daemon, CLI, MCP, and GUI processes."
  - "Gated background egress strictly behind `!inference_privacy_local_only_from_env() && cfg.enabled && cfg.remote_upload && is_remote_allowed()`."
  - "Enforced strict zero-dollar ($0.00) spend for canary evaluation under `ClutchProfile::Free` or `local_only` modes, capping paid evaluations at $0.02/day."
requirements-completed: [DAEMON-01, DAEMON-02, DAEMON-03, DAEMON-04]
completed: 2026-12-09
---

# Phase 638 Summary: Single-Leader Daemon Autonomic Worker

## Overview
Phase 638 implements the single-leader filesystem lease lock, privacy-guarded background OTLP spool drain and signed Helios intelligence bundle refresh, and a budget-capped micro-shadow canary scheduler for the orchestrator daemon.

## Delivered Requirements
- **DAEMON-01 (Single-Leader Lease Lock):**
  - Implemented `AutonomicLeaseLock` targeting `~/.vox/locks/autonomic-worker.lock` in `crates/vox-orchestrator/src/orch_daemon/autonomic_worker.rs`.
  - Supports non-blocking exclusive lock acquisition, heartbeat updates, and stale lock reclamation on previous crash.
- **DAEMON-02 (Telemetry Drain & Signed Bundle Sync):**
  - Added `background_telemetry_egress_allowed` checking `!inference_privacy_local_only_from_env() && cfg.enabled && cfg.remote_upload && is_remote_allowed()`.
  - Configured `AutonomicScheduleState` for 15-minute OTLP spool draining and 6-hour (or `< 1h` to expiry) signed `CommunityIntelligenceBundleV1` synchronization.
- **DAEMON-03 (Micro-Shadow Canary Scheduler):**
  - Implemented `plan_micro_shadow_canary` with a `<= $0.02/day` budget cap, enforcing `$0.00` under `ClutchProfile::Free` or `local_only`.
  - Assigns `route_profile = "canary"` and evaluates candidates using an 8-case Wilson-CI evaluation queue via `adaptation::bench_queue`.
- **DAEMON-04 (Hermetic Test Verification):**
  - Validated all lease locking, zero-egress air-gap boundaries, and expiry checks with `5/5` hermetic unit tests in `crates/vox-orchestrator/src/orch_daemon/autonomic_worker.rs` passing in `0.00s`.
