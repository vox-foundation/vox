//! Phase 36 (`BOT-01..04`): Guarded Self-Healing Doc Draft-PR Bot.
//!
//! Provides:
//! - Human-reviewed draft-PR generation (`BOT-01`) with `[path:Lstart-Lend]` evidence citations;
//!   never auto-merges or commits directly to `main`.
//! - Strict path-scope enforcement (`BOT-02`): only `docs/src/**` (excluding `*.generated.md`
//!   and `docs/src/archive/**`), rejecting `.rs`, `.vox`, `Cargo.toml`, and `contracts/**`.
//! - Pre-PR verification gates (`BOT-03`): frontmatter check, Mermaid structural validation,
//!   balanced code fences, and valid `[path:Lstart-Lend]` citations before opening a draft PR.
//! - Concurrency (`<= 3` open draft PRs), in-place branch updates, and acceptance/rejection
//!   metrics ledger with auto-pause (`BOT-04`).

mod advisory_runner;
mod bot_ledger;
mod evidence_spans;
mod verify_grounded;

#[cfg(test)]
mod tests;

pub use advisory_runner::{
    VerifyRunOptions, VerifyRunReport, run_advisory_claim_verification,
    run_advisory_claim_verification_with_judge, run_advisory_claim_verification_with_options,
    run_self_heal_bot_check,
};
pub use bot_ledger::{
    BotDraftPrSpec, BotMetricsLedger, BotPatchRejection, CandidateDocPatch,
    MAX_CONCURRENT_BOT_DRAFT_PRS, MIN_BOT_ACCEPTANCE_PRECISION, validate_bot_patch_scope_and_gates,
    validate_bot_subsystem_slug, validate_bot_target_path,
};
pub(crate) use evidence_spans::contract_line_citation;
pub use evidence_spans::inherit_relevant_doc_anchors;
pub use verify_grounded::{
    build_doc_symbol_span_hashes, extract_doc_claims_at_head, verify_claim_grounded,
    verify_claim_grounded_detailed, verify_claim_grounded_with,
};
