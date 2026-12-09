# Phase 639 — Thinking Budgets, Capability Ledger, GUI and E2E Audit

## Architectural Decisions
- Implement offline cross-catalog pricing/enrichment updates.
- Introduce `ModelCapabilityOverrideLedgerV1` for runtime capability downgrades on error.
- Expose routing diagnostic telemetry (`404` tombstones, capability overrides, bundle status) to Vox Axis GUI.

## Constraints & Invariants
- **Thinking Budgets**: Reasoning tokens must respect `max_tokens` limits for short replies.
- **`layers.toml`**: No dependencies in `vox-orchestrator-mcp`.

## Verification Gates
- Conduct full E2E audit.
- Validate GUI observability exposure.
- Confirm milestone audit completion in `v11.3-MILESTONE-AUDIT.md`.
