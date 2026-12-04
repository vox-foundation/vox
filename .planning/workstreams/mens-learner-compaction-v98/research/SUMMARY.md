# Project Research Summary — v9.8 (`mens-learner-compaction-v98`)

Two read-only audits (2026-12-01) replace the 4-agent research pass. Full transcripts:
compaction audit `conversation://9dd63da1-ab76-4ad0-a7fa-d6938761ac71`, session-log study
`conversation://3bb35906-c27e-43a6-b5c5-8d5a6b8f7bda`.

## Key Findings

### A. Context compaction (today: masking + drop, no summarizer)
- Production path: `vox-orchestrator-mcp/src/chat_tools/chat/conversation.rs` `bound_messages_by_strategy` (:210) runs every turn with **fixed** budgets 2.4k / 4k / 8k (:38, :62-69), not the model window. GUI meter (`vox-gui/src/commands/context_budget.rs`) shows 128k/102.4k from `CompactionConfig` — split brain.
- Token count: tiktoken `cl100k_base` for every provider (`context/token_optimization.rs:6-8`).
- Pipeline: clear stale tool results (:100) → `CompactionEngine::mask_stale_tool_observations` (`compaction.rs:467`, blake3 receipts with no backing store) → keep first msg (if ≤20%), pinned regex `SessionWorkingMemory`, tail; **middle silently dropped**.
- No LLM summary; not incremental; rewriting old turns breaks prompt-cache prefix; working-memory insert shifts prefix.
- Lossy storage: persisted history trimmed to 100 (`MAX_PERSISTED_HISTORY_ENTRIES`, conversation.rs:28/:421); `chat_compact_up_to` (`history.rs:177`) overwrites history.
- `Session::compact`/`compact_auto` are lossless (`archived_turns`, `session/state.rs:217-301`) but `assemble_llm_messages` (`session/manager/mutations.rs:294`) has no production caller.
- `HookEvent::BeforeCompaction/AfterCompaction` (`vox-skills/src/hooks.rs:20-21`) never fired; `MemoryManager::flush_before_compaction` (`memory/manager.rs:606`) tests only.
- **5 duplicate paths:** CompactionEngine, MCP bound_messages, chat_compact_up_to, intra-turn masking (`agent_loop/context_and_memo.rs:37,95`), AiTaskProcessor notes (`runtime.rs:298,490`). `summary.rs` is unused metrics. `vox-cli/src/commands/compact.rs` is unrelated (source canonicalizer).
- Good base: `ConversationCompactionAudit` (conversation.rs:75) telemetry; `compaction_trigger.rs` strategy picker (flag `compaction_5layer`).

### B. Session logs (capture code exists; ~zero usable data)
- Counts: `llm_interactions`=0, `llm_feedback`=0, `agent_session_events`=0, `agent_oplog`=0; `agent_operations` 27k rows (~70% GUI polling, `session_id` NULL); `agent_events` 22.8k content-free.
- Agent loop sets `telemetry_skip_interaction: true` for VoxLocal/Ollama and never sets session/trace ids (`agent_loop/turn_events.rs:79,106,147`) → **local MENS turns never logged**.
- `llm_interactions.prompt` flattens roles/tool calls and re-stores full prompt per iteration (quadratic) (`vox-actor-runtime/src/llm/chat.rs:309`); no redaction, no retention, no consent tier.
- `FeedbackCollector::submit_feedback` no caller; orchestrator `FeedbackStore` (Overrule etc.) in-memory only; gamify thumbs unlinked.
- Auto-DPO pairs written into `agent_events` (`batch_and_eval_gate.rs:522-641`) with **no reader**.
- `a2a_traces.jsonl` schema mismatches `trace_ingest.rs:8-29` (all rows → None); `mix-agents.yaml` reads raw dogfood JSONL bypassing redaction/firewall.
- Two redactors: `vox-redact` vs `harness_union.rs:212-257` (split brain).
- Best raw-log base: `agent_session_events` (typed, append-only, 365-day retention).
- Real trajectories exist only outside Vox: `~/.claude/projects/-Users-brbrainerd-dev-vox*` (953 MB), `~/.gemini/antigravity/brain/`. **Decision (user, 2026-12-01):** ingest only user prompts, tool calls/results and oracle outcomes — never vendor-written completions.

## Implications for Roadmap
1. Compaction SSOT first (unblocks the `harness` "condense" capability and gives the learner a `compacted` event).
2. Trace-event schema + writer fixes before the learner (otherwise data-starved).
3. Learner derivation is pure/re-runnable over immutable raw events; labeling policy versioned in `contracts/mens/`.
4. Held-out suites for the 4 new `harness` capabilities and the exec-verified Rust bench must be frozen and registered in `HeldoutFirewall` **before** any corpus build.
5. Retrain/gate last, one Metal job at a time; publish to `vox-foundation/*`.

## Watch Out For
- Prompt-cache invalidation from masking every turn (mask only at compaction events).
- Self-training collapse: stamp `model_revision`; positives from MENS outputs require an external oracle.
- Reward hacking via re-ask heuristic / polling tools; drop `vox_pending_approvals`, `vox_feedback_list`, `vox_mesh_nodes` at derivation.
- Eval contamination from `vox harness eval` sessions; hold out by session hash.
- Tool-catalog drift; stamp `tool_catalog_digest`, re-validate at derivation.

## Sources
- Anthropic context editing (`clear_tool_uses`), Factory.ai anchored iterative summarization, JetBrains 2025 observation-masking study, SWE-agent history processors.
