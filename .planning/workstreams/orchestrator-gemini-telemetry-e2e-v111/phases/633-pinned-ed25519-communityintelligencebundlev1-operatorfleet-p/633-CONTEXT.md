# Phase 633: Pinned Ed25519 `CommunityIntelligenceBundleV1` (`OperatorFleet` + `PublicCommunityK20`) & Closed-Loop Model Learning - Context

**Gathered:** 2026-12-08
**Status:** Ready for planning
**Mode:** Auto-generated (infrastructure phase via `/gsd-autonomous`)

<domain>
## Phase Boundary

Fix `CommunityIntelligenceBundleV1` unpinned Ed25519 signature verification, support `OperatorFleet` (`k >= 1, n >= 5`, pinned operator signer) alongside `PublicCommunityK20` (`k >= 20, n >= 50`), wire `vox telemetry intelligence sync` to live remote fetch/verify/cache, and prove empirical telemetry shifts `decide()` automatic model selection (`LEARN-01..04`).

</domain>

<decisions>
## Implementation Decisions

- Pin Foundation Ed25519 public key + Clavis `VoxTelemetryBundleSignerAllowlist` (`VOX_TELEMETRY_BUNDLE_SIGNER_ALLOWLIST`) in `verify_bundle_signature()`; reject any unpinned self-signed payload (`LEARN-01`).
- Serve live Postgres-queried `OperatorFleet` and `PublicCommunityK20` bundles from `vox-ops-intelligence` on Helios (`LEARN-02`).
- Wire `vox telemetry intelligence sync` -> `sync_community_intelligence_from_remote()` supporting `/v1/intelligence/bundle.v1.json` (`LEARN-03`).
- Prove via unit + live E2E tests that synced bundle priors & local `model_scoreboard`/`model_benchmark_results` shift `decide()` model selection across `efficiency`, `balanced`, and `genius` (`LEARN-04`).

</decisions>
