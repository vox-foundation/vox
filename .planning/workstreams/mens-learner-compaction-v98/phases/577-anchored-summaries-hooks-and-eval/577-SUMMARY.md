# Phase 577 Summary — Anchored Incremental Summaries, Compaction Hooks/Audit & Compaction Eval

**Completed:** 2026-12-03
**Workstream:** `mens-learner-compaction-v98`
**Requirements Closed:** `COMPACT-03`, `COMPACT-06`, `COMPACT-07`, `COMPACT-08`

## What Changed

### 1. Anchored Incremental Summary (`COMPACT-03`)
- Added `AnchoredSummary`, `CompactionCondenseBudget`, `CondenseSummaryResult`, `ANCHORED_SUMMARY_HEADER_PREFIX`, `extract_deterministic`, `merge_incremental`, `to_pinned_system_turn`, `parse_from_llm_output`, `build_condense_prompt`, `to_memory_facts`, and `ContextCompactor::inject_anchored_summary` in `crates/vox-orchestrator/src/compaction.rs` and re-exported them from `crates/vox-orchestrator/src/lib.rs`.
- Summaries carry five explicit Markdown sections (`Intent`, `Decisions`, `Files Touched`, `Open TODOs`, `Errors / Blockers`) and merge incrementally across compactions while keeping leading static `"system"` prefixes byte-identical.

### 2. `context_condense` Selection & Bounded LLM Summarizer (`COMPACT-06`)
- Added `SelectionIntent::context_condense()` and local `context_condense` / `harness` / `LongContext` preference scoring in `crates/vox-orchestrator/src/models/select.rs`.
- Added `crates/vox-orchestrator-mcp/src/chat_tools/chat/compaction_condense.rs` (wired via `chat/mod.rs`) with `load_prior_anchored_summary`, `save_anchored_summary`, and `condense_dropped_turns`, calling `vox_actor_runtime::llm::llm_chat` under token/latency/cost budget (`CompactionCondenseBudget`) and falling back deterministically on missing candidate, privacy filter, provider error, timeout, or unstructured output.

### 3. Compaction Hooks, Pre-Compaction Memory Flush & Trace/Telemetry Audit (`COMPACT-07`)
- Added `hook_registry: Arc<vox_skills::HookRegistry>` to `ServerState` (`crates/vox-orchestrator-mcp/src/server_state.rs`) and exposed `memory_tools::config` (`pub(crate) mod config`).
- Extended `ConversationCompactionAudit` in `crates/vox-orchestrator-mcp/src/chat_tools/chat/conversation.rs` with `compacted`, `prefix_stable`, `summarizer_model`, `summarizer_tokens_in`, `summarizer_tokens_out`, `summarizer_latency_ms`, `summarizer_fallback`, `flushed_memory_facts`, and `hooks_fired`, and surfaced key summary fields in `persist_and_envelope.rs`.
- Wired `HookEvent::BeforeCompaction`, `MemoryManager::flush_before_compaction`, incremental `AnchoredSummary` condensation/injection, `HookEvent::AfterCompaction`, structured `tracing::info!`, and `VoxDb::append_session_event(..., "compacted", ...)` across both `load_conversation_with_model_audit` (`conversation.rs`) and `chat_compact_up_to` (`history.rs`).

### 4. CI-Gated Compaction Eval (`COMPACT-08`)
- Added committed 3-transcript, 15-probe benchmark fixture `contracts/eval/compaction-eval-v1.json` (`min_probe_recall: 0.80`, `min_continuation_pass: 0.80`).
- Implemented `vox harness eval compaction` in `crates/vox-cli-research/src/harness/compaction_eval.rs` (declared in `harness/mod.rs`, dispatched via `EvalSubcmd::Compaction` in `harness/eval.rs`, registered as `compaction-eval-gate` golden task, and added `harness/eval/compaction` to `crates/vox-cli/tests/fixtures/command_catalog_paths_baseline.txt`).

## Verification (Post-Final-Edit Raw Results)
- `cargo test -p vox-orchestrator --features token-counting --lib compaction`: `30 passed; 0 failed`
- `cargo test -p vox-orchestrator --lib models::select::tests::context_condense`: `1 passed; 0 failed`
- `cargo test -p vox-orchestrator --test compaction_ssot_gate`: `1 passed; 0 failed`
- `cargo test -p vox-orchestrator-mcp --lib chat_tools::chat::`: `199 passed; 0 failed` (with isolated `history` re-verified `2 passed; 0 failed`)
- `cargo test -p vox-cli-research --lib harness::`: `68 passed; 0 failed`
- `cargo test -p vox-cli --test command_catalog_paths_baseline`: `1 passed; 0 failed`
- `cargo clippy -p vox-orchestrator -p vox-orchestrator-mcp -p vox-cli-research --tests -- -D warnings`: `0` warnings/errors
- `cargo run -p vox-arch-check`: exited `0`
- `target/debug/vox harness eval compaction`: `probe_recall=100.00%`, `continuation=100.00%`, `prefix_stable=true`, `passes=2` on all 3 transcripts, `mean_ratio=0.81x` (`PASS`)
- `target/debug/vox harness eval --samples 1`: `7 passed; 0 failed; 1 skipped`
- `target/debug/vox ci ssot-drift`: exited `0` (`nested SSOT guards OK`)
