# Requirements: Milestone `v9.8` (`mens-learner-compaction-v98`)

**Defined:** 2026-12-01
**Core Value:** Long agent sessions keep their facts when compacted, every orchestrator session becomes re-derivable training signal, and the `rust` and `harness` spokes ship only once they beat their bases at `p < 0.05`.

## v1 Requirements

### 1. One SOTA Context Compactor (`COMPACT`)

- [x] **COMPACT-01**: All compaction goes through one `ContextCompactor` SSOT in `vox-orchestrator/src/compaction.rs` (evolving `CompactionEngine`); MCP chat (`conversation.rs`), `chat_compact_up_to` (`history.rs`), intra-turn masking (`context_and_memo.rs`) and task-note compaction (`runtime.rs`) become thin callers, unused `summary.rs` is deleted, and an `rg`/arch-check gate fails on any second masking or trim implementation.
- [x] **COMPACT-02**: The trigger fires at a configurable fraction (default 80%) of the selected model's real context window from the model registry, minus reserved output tokens, using the provider's tokenizer when known; the GUI context meter shows the same numbers; a provider context-overflow error triggers one emergency compaction and a single retry.
- [x] **COMPACT-03**: When triggered, the dropped span is condensed into a structured anchored summary (sections: intent, decisions, files touched, open TODOs, errors/blockers) that is merged incrementally into the prior summary; a test proves facts from the first compaction survive a second.
- [x] **COMPACT-04**: Compaction keeps the system prompt + tool-definition prefix byte-identical and does not rewrite history below the trigger (tool-output masking runs only at compaction events); a test asserts prefix bytes are unchanged across turns below the trigger.
- [x] **COMPACT-05**: Every turn is stored append-only (no 100-entry trim, no history overwrite); masked/compacted content is addressable by blake3 digest or turn id, and a `vox_context_fetch` MCP tool returns the original bytes.
- [x] **COMPACT-06**: Summarization calls `vox_actor_runtime::llm` with task class `context_condense` (selected by `models::select`, so a MENS spoke can serve it), stays within a configured token/latency budget, and falls back to deterministic extraction on failure or timeout.
- [x] **COMPACT-07**: `HookEvent::BeforeCompaction`/`AfterCompaction` fire and `MemoryManager::flush_before_compaction` runs on every compaction; `ConversationCompactionAudit` gains summarizer model, tokens in/out, latency, prefix-stable flag and fallback flag, emitted as telemetry and as a `compacted` trace event.
- [x] **COMPACT-08**: A maintainer can run `vox harness eval compaction` over fixed long transcripts with probe questions and task-continuation checks, comparing no-compaction vs compacted; CI gates probe recall and continuation success against a committed threshold.

### 2. Append-Only Session Trace Log (`TRACE`)

- [x] **TRACE-01**: `agent_session_events` is extended (additive nullable columns: `turn_id`, `trace_id`, `seq`, `schema_version`, `redaction_version`, `consent_tier`, `actor`, `parent_event_id`) and carries `vox.trace_event.v1` envelopes defined by `contracts/telemetry/trace-event.v1.schema.json`, with a CI check that schema changes are additive only and unknown keys round-trip.
- [x] **TRACE-02**: Agent-loop turns, including VoxLocal/Ollama (local MENS), emit structured `user_msg`, `llm_request`, `llm_response`, `tool_call`, `tool_result`, `harness_intervention` and `turn_end` events linked by session/turn/tool-call ids; large text is stored once by content hash (no per-iteration prompt duplication); `agent_operations` rows carry session/turn/tool-call ids.
- [x] **TRACE-03**: Each response event records provenance: model id, provider, MENS adapter digest, system-prompt digest, tool-catalog digest and harness git sha.
- [x] **TRACE-04**: Late feedback is appended as `label` events (`target_event_id`, signal, value, source, confidence): re-ask resolution, tool error/schema failure, verification/CI result, oplog `undone`/revert, `FeedbackStore` resolutions (incl. Overrule), thumbs and cancel/interrupt; auto-DPO repairs become `label` events instead of opaque `agent_events` rows.
- [x] **TRACE-05**: Training capture is local opt-in (separate from `vox telemetry consent`), content is redacted on write through the single `vox-redact` implementation (the `harness_union.rs` redactor is folded in), a `contracts/db/retention-policy.yaml` row bounds trace retention, and `vox learner export|delete --session` work; trace content never enters the telemetry upload spool.

### 3. Automatic Session-Log Learner (`LEARN`)

- [x] **LEARN-01**: A pure, versioned `vox-corpus` episode builder turns raw trace events into episodes (turns, tool calls/results, outcomes, joined labels) deterministically; rebuilding twice yields identical digests.
- [x] **LEARN-02**: A versioned labeling policy under `contracts/mens/` maps episodes to SFT rows, DPO pairs and eval items; changing the policy and re-running regenerates the dataset from unchanged raw events with no re-collection.
- [x] **LEARN-03**: Admission runs redaction, vendor-name/secret filter, the fail-closed `HeldoutFirewall` + `SalvageFirewall`, dedup, diversity gate and tool-call validation against the current catalog; it drops GUI polling tools and eval-gate sessions, holds out whole sessions by hash, and requires an external oracle for positives produced by MENS itself.
- [x] **LEARN-04**: An importer reads Claude Code and Antigravity transcripts keeping only user prompts, tool calls/results and oracle outcomes (vendor-written completions excluded and asserted absent by test), emitting trace events tagged with their origin; `vox learner run` emits `TrainingRecordV2` rows (`origin = live_session`, source event ids, policy version) sealed via `dataset_snapshot` and consumable by the harness corpus builder.

### 4. Exec-Verified Rust Corpus & `rust` Retrain (`RUST`)

- [x] **RUST-05**: A standalone Rust corpus of self-contained `std`-only functions with unit tests is built, where every row compiles under `rustc --edition 2024` and its tests pass in a sandboxed run (failing rows are dropped, with counts in a provenance report), decontaminated against `rust_bench`.
- [x] **RUST-06**: `rust_bench` is expanded (≥ 80 items) and frozen in `HeldoutFirewall` before the corpus build, so the gate has enough items to detect a real gain.
- [x] **RUST-07**: The `rust` spoke is retrained on `Qwen3.5-4B` and `Qwen3.5-9B` (one Metal job at a time) and gated with the blocking McNemar gate; a passing adapter is published, a failing one is recorded honestly in `contracts/reports/mens-v98-rust-spoke-summary.json`.

### 5. Real Traces & Four New `harness` Capabilities (`HARN`)

- [x] **HARN-05**: Four held-out suites are frozen and registered in `HeldoutFirewall` before any training data is built: skill dispatch from a `Qwen3-Embedding-0.6B` shortlist (incl. "no skill fits"), edits/patches that apply cleanly, ignoring instructions injected in tool output, and condensing a long session so a follow-up task succeeds.
- [x] **HARN-06**: Base models (`Qwen3.5-4B`, `Qwen3.5-9B`, `FrogNano-4B-2609`) are scored on the four new suites plus `agent_episodes` to set baselines (`contracts/reports/mens-v98-harness-baselines.json`).
- [x] **HARN-07**: The `harness` corpus is rebuilt from learner-derived real multi-turn traces plus targeted, oracle-verified slices for each of the four capabilities, with per-slice provenance and zero overlap with held-out suites.
- [x] **HARN-08**: The `harness` spoke is retrained and gated on all suites with the blocking McNemar gate (`p < 0.05`, no capability regressions); results land in `contracts/reports/mens-v98-harness-spoke-summary.json`.
- [x] **HARN-09**: A gate-passing `harness` adapter is registered as a `context_condense` candidate in `models::select`, so `ContextCompactor` can use it, and wins or loses on the `COMPACT-08` eval.

### 6. `vox-foundation` Namespace & Publication (`HUB`)

- [x] **HUB-01**: `vox-foundation` is the default Hugging Face namespace in code, config and docs (`mens-models.md`, `hub_sync.rs`/`svg.rs`/test fixtures); no `brbrainerd/vox-mens-*` references remain; the HF Collection is recreated under `vox-foundation`.
- [x] **HUB-02**: Gate-passed spokes auto-sync to `vox-foundation/*` with plain-language cards; `vox-ml-cli mens hub sync --namespace vox-foundation` reports 100% `in_sync`; docs pass `vox-doc-pipeline --lint-only`; milestone merges with green CI and live `voxlang.org`.

## v2 Requirements (Deferred)

- **LEARN-RL-01**: Online preference optimization (DPO/KTO) on live label streams after enough real sessions accumulate.
- **COMPACT-SPOKE-01**: Dedicated tiny (`0.8B`) condense-only spoke if `harness` loses `COMPACT-08` on latency.

## Out of Scope

| Feature | Reason |
|---------|--------|
| A separate skills/dispatch hub or spoke | v9.7 bake-off: decomposed spokes lost to mono `harness`; skills are dynamic dirs, so retrieval + mono decision wins. |
| Training on vendor-written completions | User decision 2026-12-01 (vendor ToS risk). |
| New crate dependencies, crate-edge exceptions, `layers.toml` changes | Not authorized; existing crates cover scope. |
| Uploading trace content remotely | Telemetry SSOT permits only S0–S1 scalars remotely. |
| Concurrent Metal GPU jobs | One GPU process at a time on Apple Silicon. |

## Traceability

| Requirement | Phase | Status |
|-------------|-------|--------|
| COMPACT-01 | Phase 576 | Complete |
| COMPACT-02 | Phase 576 | Complete |
| COMPACT-03 | Phase 577 | Complete |
| COMPACT-04 | Phase 576 | Complete |
| COMPACT-05 | Phase 576 | Complete |
| COMPACT-06 | Phase 577 | Complete |
| COMPACT-07 | Phase 577 | Complete |
| COMPACT-08 | Phase 577 | Complete |
| TRACE-01 | Phase 578 | Complete |
| TRACE-02 | Phase 578 | Complete |
| TRACE-03 | Phase 578 | Complete |
| TRACE-04 | Phase 578 | Complete |
| TRACE-05 | Phase 578 | Complete |
| LEARN-01 | Phase 580 | Complete |
| LEARN-02 | Phase 580 | Complete |
| LEARN-03 | Phase 580 | Complete |
| LEARN-04 | Phase 580 | Complete |
| RUST-05 | Phase 581 | Complete |
| RUST-06 | Phase 579 | Complete |
| RUST-07 | Phase 581 | Complete |
| HARN-05 | Phase 579 | Complete |
| HARN-06 | Phase 579 | Complete |
| HARN-07 | Phase 582 | Complete |
| HARN-08 | Phase 582 | Complete |
| HARN-09 | Phase 582 | Complete |
| HUB-01 | Phase 576 | Complete |
| HUB-02 | Phase 583 | Complete |

**Coverage:**
- v1 requirements: 27 total
- Mapped to phases: 27 ✓
- Unmapped: 0
- Duplicates: 0

---
*Requirements defined: 2026-12-01*
