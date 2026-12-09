# Phase 635 — Dogfood and Wire Correctness

## Architectural Decisions
- Implement `is_vox_script_request` ignore logic for `.vox/` paths.
- Increase LLM unary completion timeout to 120s (`D_120S`) for frontier models.
- Prioritize locally unobserved models by preserving cached `CommunityIntelligenceBundleV1` priors.
- Unify `VoxLocal` on `:11435` with atomic, lock-free health cache.
- Switch Gemini transport to `x-goog-api-key` header authentication.

## Constraints & Invariants
- **`layers.toml`**: Zero new dependencies; no upward L2/L3 inversions.
- **Air-Gap**: `VOX_INFERENCE_PRIVACY=local_only` must prevent all external API calls.

## Verification Gates
- Verify `.vox/` directory path exclusions.
- Validate 120s timeout for >30s model responses.
- Confirm authentication header transition.
