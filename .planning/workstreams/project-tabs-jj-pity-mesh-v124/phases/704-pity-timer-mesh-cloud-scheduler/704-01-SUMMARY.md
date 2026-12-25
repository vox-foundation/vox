---
phase: 704-pity-timer-mesh-cloud-scheduler
plan: "01"
status: complete
completed: 2026-12-25
---

# 704-01 Summary — Intent Registry, Single-Flight Dedup Bus & PityFairQueue

## Built
- [intent_registry.rs](file:///Users/brbrainerd/dev/vox/crates/vox-orchestrator-queue/src/intent_registry.rs) — `CrossTabIntentRegistry` with TTL expiry, overlap warnings (`IntentConflictWarning`), and monotonic `fencing_epoch` rejection for stale holders.
- [dedup_bus.rs](file:///Users/brbrainerd/dev/vox/crates/vox-orchestrator-queue/src/dedup_bus.rs) — `SingleFlightDedupBus` + `WorkDedupKey::compute` using `vox_crypto::secure_hash` / `vox_crypto::hex_encode` (zero direct `blake3`/`sha2` imports), RAII cleanup on leader error/drop, TTL cache.
- [pity_queue.rs](file:///Users/brbrainerd/dev/vox/crates/vox-orchestrator-queue/src/pity_queue.rs) — `PityFairQueue` with monotonic aging after grace window, hard starvation ceiling override, rolling `<= 75%` foreground monopoly cap, and GPU VRAM model-affinity batching.
- Exported from [lib.rs](file:///Users/brbrainerd/dev/vox/crates/vox-orchestrator-queue/src/lib.rs).

## Verification
- `cargo test -p vox-orchestrator-queue --lib`: **102 passed; 0 failed** (`0.02s`), incl.:
  - `intent_registry::tests::overlap_warns_ttl_expires_and_stale_epoch_is_rejected`
  - `dedup_bus::tests::ddd_p10_three_concurrent_callers_execute_once`
  - `dedup_bus::tests::failed_leader_allows_retry`
  - `pity_queue::tests::ddd_p11_foreground_burst_cannot_starve_background_or_batch`
  - `pity_queue::tests::ddd_p12_model_affinity_batches_warm_model_and_reduces_swaps`
  - `pity_queue::tests::score_monotonic_and_inspectable_breakdown`
