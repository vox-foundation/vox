# Phase 636 — Single Selection Funnel and Socrates Unification

## Architectural Decisions
- Unify selection funnel by delegating `select()` calls to canonical `decide()`.
- Inject `requires_fim` and `latency_critical` hints into `ModelSelectionRequest`.
- Apply bounded Thompson-sampling exploration bonus (±0.05).
- Unify confidence thresholds across `socrates.rs`, `confidence_fusion.rs`, and `tier_cascade.rs`.
- Refactor `select.rs` inline tests to `models/select_tests.rs` (LoC reduction <1600).

## Constraints & Invariants
- **`layers.toml`**: Maintain LoC budget; zero fan-in increase.

## Verification Gates
- Confirm `select()` -> `decide()` delegation path.
- Verify threshold parity across unified modules.
- Ensure LoC budget compliance.
