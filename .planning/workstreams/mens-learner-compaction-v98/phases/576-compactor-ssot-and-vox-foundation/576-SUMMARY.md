# Phase 576 Summary — Compactor SSOT, Window-Aware Trigger, Lossless Turn Log & `vox-foundation` Namespace

**Completed:** 2026-12-03
**Workstream:** `mens-learner-compaction-v98`
**Requirements Closed:** `COMPACT-01`, `COMPACT-02`, `COMPACT-04`, `COMPACT-05`, `HUB-01`

## What Changed

### 1. Single `ContextCompactor` SSOT & CI Guard (`COMPACT-01`)
- Renamed `CompactionEngine` to `ContextCompactor` in `crates/vox-orchestrator/src/compaction.rs` (preserving `pub type CompactionEngine = ContextCompactor` for source compatibility) and re-exported `ContextCompactor`, `ArchivedContextBlob`, `CompactionPassOutcome`, `compute_context_blake3`, and `is_context_overflow_error` from `vox-orchestrator`.
- Deleted unused `crates/vox-orchestrator/src/summary.rs` (`SummaryManager`) and removed `summary_manager` / `summary_handle()` from `Orchestrator`; rewired `mcp_context::handoff_context` onto `ContextStore`.
- Removed duplicate tool-clearing/trimming logic from `crates/vox-orchestrator-mcp/src/chat_tools/chat/conversation.rs`, `message/persist_and_envelope.rs`, and `agent_loop/context_and_memo.rs`; rewired `conversation.rs`, `history.rs` (`chat_compact_up_to`), `agent_loop.rs`, and `vox-orchestrator/src/runtime.rs` onto `ContextCompactor`.
- Added `crates/vox-orchestrator/tests/compaction_ssot_gate.rs` to verify `summary.rs` stays deleted and zero duplicate masking/trim functions or literals exist outside `compaction.rs`.

### 2. Model-Window Trigger, Provider Tokenizer, Prefix Stability & Emergency Retry (`COMPACT-02`, `COMPACT-04`)
- Updated `CompactionConfig::trigger_at` to `floor(max_context_tokens * compaction_threshold) - reserved_tokens` and added `CompactionConfig::for_model_window`.
- Added provider-aware `count_tokens_for_model` in `crates/vox-orchestrator/src/context/token_optimization.rs` (`o200k_base` for `gpt-4o`/`gpt-5`/`o1`/`o3`/`o4`; `cl100k_base` otherwise).
- Added `ContextCompactor::compact_messages`, which is a verbatim no-op below trigger (never masks or mutates turns below `trigger_at()`) and leaves leading static `role == "system"` turns byte-identical even when triggered (inserting `SessionWorkingMemory` strictly after the static prefix).
- Wired `resolve_session_compaction_config` in `conversation.rs` (looking up `ModelRegistry::max_tokens` + `gui.context_budget.strategy` DB pref) and shared it with GUI `get_context_budget` in `crates/vox-orchestrator-mcp/src/gui_ops/orchestrator.rs`.
- Added `run_with_overflow_retry` in `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop.rs` for one emergency compaction + CAS archival + single retry on provider context-overflow errors.

### 3. Lossless Turn Log, CAS Archival & `vox_context_fetch` (`COMPACT-05`)
- Removed `MAX_PERSISTED_HISTORY_ENTRIES` / `trim_persisted_history` (`conversation.rs`, `persist_and_envelope.rs`) and lifted `chat_load_workspace_transcript_turns` clamp in `crates/vox-db/src/codex_chat.rs` & `chat/hydrate.rs` from `100..=500` to `10_000`.
- Preserved append-only `chat_raw_history:{session_id}` and archived all masked/capped/compacted payloads in both `ContextStore` (`context_cas:<blake3>`, `context_turn:<sid>:<tid>`) and `VoxDb` CAS (`store` + `bind_name`).
- Implemented and registered `vox_context_fetch` across `handlers_compaction.rs`, `dispatch_domains/chat_session.rs`, `input_schemas/`, `contracts/mcp/tool-registry.canonical.yaml`, `contracts/operations/catalog.v1.yaml`, and synced generated docs/capabilities.

### 4. `vox-foundation` Default Namespace (`HUB-01`)
- Added `DEFAULT_NAMESPACE = "vox-foundation"` and `resolve_namespace_or_default` in `crates/vox-populi/src/mens/hub_repo.rs` and wired `vox-ml-cli mens hub` subcommands to default to `vox-foundation` when unset.
- Replaced all remaining `brbrainerd/vox-mens` references across `README.md`, `docs-astro/README.md`, docs, `crates/vox-gui/README.md`, and `contracts/reports/mens-v96-ladder-summary.json`.

## Verification (Post-Final-Edit Raw Results)
- `cargo test -p vox-orchestrator --features token-counting --lib compaction`: `26 passed; 0 failed`
- `cargo test -p vox-orchestrator --features token-counting --lib token_optimization`: `2 passed; 0 failed`
- `cargo test -p vox-orchestrator --test compaction_ssot_gate`: `1 passed; 0 failed`
- `cargo test -p vox-orchestrator --features runtime --test context_compaction_wiring_test`: `1 passed; 0 failed`
- `cargo test -p vox-db --lib codex_chat`: `10 passed; 0 failed`
- `cargo test -p vox-orchestrator-mcp --lib chat_tools::chat::conversation`: `9 passed; 0 failed`
- `cargo test -p vox-orchestrator-mcp --lib chat_tools::chat::history`: `2 passed; 0 failed`
- `cargo test -p vox-orchestrator-mcp --lib chat_tools::chat::agent_loop`: `57 passed; 0 failed`
- `cargo test -p vox-orchestrator-mcp --lib gui_ops::orchestrator`: `15 passed; 0 failed`
- `cargo test -p vox-orchestrator-mcp --lib memory_tools`: `20 passed; 0 failed`
- `cargo test -p vox-orchestrator-mcp --lib registry`: `23 passed; 0 failed`
- `cargo test -p vox-orchestrator-mcp --lib input_schemas`: `15 passed; 0 failed`
- `cargo test -p vox-orchestrator-mcp --test capability_tool_dispatch --test history_tool_dispatch --test autonomous_tool_dispatch_tests --test floor_entry_points_tests`: `10 passed; 0 failed` (`6+2+1+1`)
- `cargo test -p vox-populi --features mens-hf-hub --lib mens::hub`: `186 passed; 0 failed; 2 ignored`
- `cargo test -p vox-ml-cli --features gpu,execution-api,mens-hf-hub --lib commands::mens::hub`: `10 passed; 0 failed`
- `cargo clippy -p vox-orchestrator -p vox-orchestrator-mcp -p vox-db -p vox-populi --lib -- -D warnings`: `0` errors/warnings
- `cargo run -p vox-arch-check`: exited `0`
- `target/debug/vox ci ssot-drift`: exited `0` (`nested SSOT guards OK`)
- `target/debug/vox-doc-pipeline --lint-only`: exited `0` (`no hard errors`)
- `rg -n "brbrainerd/vox-mens" README.md crates docs docs-astro mens contracts scripts`: `0` hits
