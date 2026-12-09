# Phase 638 — Single Leader Daemon Autonomic Worker

## Architectural Decisions
- Implement singleton daemon via filesystem lease lock (`~/.vox/locks/autonomic-worker.lock`).
- Periodic (15m OTLP drain / 6h bundle refresh) background maintenance.
- Budget-capped canary scheduling (`<= $0.02/day`) for Wilson-CI evaluations.

## Constraints & Invariants
- **Air-Gap**: Strictly gate remote upload on `!local_only && remote_allowed()`.
- Maintain strict budget caps for `Free` tier (`$0.00`).

## Verification Gates
- Validate lease-lock exclusivity across processes.
- Confirm air-gap egress safety.
- Verify periodic bundle refresh and OTLP spool drain.
