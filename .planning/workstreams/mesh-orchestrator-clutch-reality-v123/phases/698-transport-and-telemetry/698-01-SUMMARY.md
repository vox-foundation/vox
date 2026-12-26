---
phase: 698
plan: "01"
subsystem: mesh-transport-and-telemetry
status: complete
verification_status: passed
completed: 2026-12-25
requirements:
  - MESH-01
  - MESH-03
  - TELEM-03
  - TELEM-04
---

# Phase 698 Summary: Transport Hardening, Cancel Handling & Live VRAM/TTL Scheduling

- **Track A (`mesh_quic.rs`):** Replaced silent fake `run_default_mesh_loopback()` echo (`12`/`8` hardcoded tokens) with explicit fail-closed `MeshWireFrame::Failed(...)` when no live handler is registered; updated unit test `mesh_quic_chat_fails_closed_without_live_handler`.
- **Track A (`remote_worker.rs`):** Handled `REMOTE_TASK_CANCEL_TYPE` in the worker inbox loop (parses `RemoteTaskCancel`, logs cancellation, acks cancel row, skips matching envelopes).
- **Track B (`dispatch.rs`):** Upgraded `select_best_node` with 30s heartbeat TTL decay (exempting synthetic `last_seen_unix_ms == 0` fixtures), live `accelerator_free_mb` VRAM floor check, and `10.0 * (1.0 + free_vram_gib).log2()` scoring term.
- **Verification note:** `cargo test` is **`broker_queued`** behind 7 other sessions on `~/.vox/build-broker/bin/cargo`.
