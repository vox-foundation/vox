# Phase 637 — Universal Facade Telemetry and Runtime Failover

## Architectural Decisions
- Emit `TelemetryEvent::ModelCall` exactly once per turn via `vox_actor_runtime::llm`.
- Record HTTP 404 model errors in `~/.vox/cache/model-tombstones.v1.json` with a 1-hop reroute limit.
- Expose Bradley-Terry arena feedback to `ModelRegistry` for live model outcome updates.

## Constraints & Invariants
- **Air-Gap**: Ensure synthetic `route_profile` values ("bench", "canary") never egress if `local_only` is set.
- No redundant telemetry emission in `llm_bridge`.

## Verification Gates
- Validate telemetry event frequency and scope.
- Confirm tombstone-based 404 reroute logic.
- Verify air-gap egress safety for profile data.
