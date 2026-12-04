# Roadmap: Vox

## Milestones

- ✅ **v9.7 Multi-Spoke QLoRA Training, Live Spoke Gates & Hybrid Prefix-KV Eval Acceleration (`mens-spokes-and-prefix-eval-v97`)** — Phases 570–575 (complete, `24/24` requirements, PR #756)
- 🚧 **v9.8 Mens Learner, SOTA Compaction & Spoke Retrain (`mens-learner-compaction-v98`)** — Phases 576–583 (active, `27/27` requirements mapped)

## Overview

Milestone `v9.8` collapses five duplicate compaction paths into one model-window-aware `ContextCompactor` SSOT with a byte-stable cache prefix and a lossless append-only turn log, and moves the default Hugging Face namespace to `vox-foundation` (`Phase 576`). It then adds anchored incremental LLM summaries via the `context_condense` task class, compaction hooks, audit telemetry, and a CI-gated compaction eval (`Phase 577`). It extends `agent_session_events` into an append-only `vox.trace_event.v1` session log with linked ids, provenance, late `label` events, and opt-in redacted local capture (`Phase 578`). Held-out suites for exec-verified Rust and four new `harness` capabilities are frozen in `HeldoutFirewall` and base baselines are scored before any corpus build (`Phase 579`). A pure, versioned session-log learner turns raw events and third-party transcripts (no vendor completions) into sealed `TrainingRecordV2` snapshots (`Phase 580`). The `rust` spoke is retrained on an exec-verified corpus (`Phase 581`), and the `harness` spoke is retrained on learner traces plus capability slices and registered as a `context_condense` candidate (`Phase 582`). Gate-passed spokes publish to `vox-foundation/*` and the milestone closes (`Phase 583`).

## Global Hardware & Workspace Invariants

- **Zero New Dependencies / Layer Integrity:** `0` `Cargo.lock` additions and `0` `crate-edges.allow.v1.json` / `layers.toml` exceptions.
- **Apple Silicon Metal 1-GPU Discipline:** only **`1` Metal GPU process at a time** across baseline, training, and gate runs. Phases 579, 581 and 582 hold the GPU and run strictly in order. Never run `cargo build --release` while a `vox-ml-cli` Metal job is live (`pgrep -fl vox-ml-cli` preflight).
- **Held-out before data:** `rust_bench` (≥ 80) and the four new `harness` suites are frozen in `HeldoutFirewall` (Phase 579) before any v9.8 corpus build or training (Phases 580–582).
- **Trace privacy:** trace content stays local, is redacted on write, and never enters the telemetry upload spool. Only S0–S1 scalars go remote.
- **No vendor completions:** third-party transcripts contribute only user prompts, tool calls/results and oracle outcomes.
- **Wave Isolation:** CPU waves whose file sets do not overlap are `[PARALLEL-SAFE]`. Shared-file wiring and all Metal GPU waves are `[SEQUENTIAL]`.

---

## Phases

- [x] **Phase 576: Compactor SSOT, Window-Aware Trigger, Lossless Turn Log & `vox-foundation` Namespace** - One `ContextCompactor`, real-window trigger + overflow retry, byte-stable prefix, append-only turns + `vox_context_fetch`, default HF namespace `vox-foundation` (`COMPACT-01`, `COMPACT-02`, `COMPACT-04`, `COMPACT-05`, `HUB-01`).
- [x] **Phase 577: Anchored Incremental Summaries, Compaction Hooks/Audit & Compaction Eval** - Structured anchored summary via `context_condense`, deterministic fallback, hooks + memory flush + audit fields, `vox harness eval compaction` CI gate (`COMPACT-03`, `COMPACT-06`, `COMPACT-07`, `COMPACT-08`).
- [x] **Phase 578: Append-Only `vox.trace_event.v1` Session Trace Log** - Additive schema, structured turn events incl. local MENS, provenance stamps, late `label` events, opt-in redacted capture + retention (`TRACE-01..05`).
- [x] **Phase 579: Frozen Held-Out Suites & Base Baselines** - `rust_bench` ≥ 80 and four new `harness` suites frozen in `HeldoutFirewall`, three bases scored (`RUST-06`, `HARN-05`, `HARN-06`).
- [x] **Phase 580: Automatic Session-Log Learner** - Deterministic episode builder, versioned labeling policy, fail-closed admission, transcript importer, sealed `TrainingRecordV2` snapshots (`LEARN-01..04`).
- [x] **Phase 581: Exec-Verified Rust Corpus & `rust` Spoke Retrain** - Compile+test-verified `std`-only corpus, sequential `4B`/`9B` retrain and blocking McNemar gate (`RUST-05`, `RUST-07`).
- [ ] **Phase 582: Real-Trace `harness` Corpus, Retrain & `context_condense` Candidate** - Learner traces + four oracle-verified capability slices, retrain + gate, register a gate-passing adapter for compaction (`HARN-07`, `HARN-08`, `HARN-09`).
- [ ] **Phase 583: `vox-foundation` Publication, Docs Parity & Closure** - Auto-sync gate-passed spokes, 100% `in_sync`, docs lint, green CI merge (`HUB-02`).

---

## Phase Details

### Phase 576: Compactor SSOT, Window-Aware Trigger, Lossless Turn Log & `vox-foundation` Namespace
**Goal**: Every compaction path in the workspace runs through one `ContextCompactor`. It triggers on the selected model's real context window, keeps the cached prompt prefix byte-identical, and never loses a turn. HF publication defaults to the `vox-foundation` namespace.
**Depends on**: Phase 575 (`v9.7` shipped baseline)
**GPU Discipline**: 100% CPU (`0` Metal jobs). Wave 1 `[PARALLEL-SAFE]`: compactor core/trigger (`vox-orchestrator`), turn store + `vox_context_fetch` (`vox-orchestrator-mcp`), `vox-foundation` rename (`vox-populi` hub + docs). Wave 2 `[SEQUENTIAL]`: caller rewiring + duplicate-path deletion + gate.
**Requirements**: `COMPACT-01`, `COMPACT-02`, `COMPACT-04`, `COMPACT-05`, `HUB-01`
**Success Criteria** (what must be TRUE):
  1. `conversation.rs`, `history.rs` (`chat_compact_up_to`), `context_and_memo.rs` and `runtime.rs` call `ContextCompactor` in `vox-orchestrator/src/compaction.rs`, `summary.rs` is deleted, and an `rg`/arch-check gate fails CI when a second masking or trim implementation is added.
  2. For a model whose registry window is N, compaction fires at `0.8·N − reserved_output` tokens (configurable) and is counted with the provider tokenizer when known. The GUI context meter shows the same numbers. An injected provider context-overflow error causes exactly one emergency compaction and one retry.
  3. A test proves the system prompt + tool-definition prefix bytes are unchanged across turns below the trigger, and that tool-output masking runs only at compaction events.
  4. Persisted history grows past 100 entries with no overwrite. `vox_context_fetch` returns the original bytes of a masked/compacted turn by blake3 digest or turn id.
  5. `rg 'brbrainerd/vox-mens'` over code, config, test fixtures and docs returns 0 hits. `vox-foundation` is the default namespace in `hub_sync.rs`/`svg.rs`/`mens-models.md`, and the HF Collection exists under `vox-foundation`.
**Plans**: 1 (`576-SUMMARY.md` — complete)

---

### Phase 577: Anchored Incremental Summaries, Compaction Hooks/Audit & Compaction Eval
**Goal**: Compaction condenses the dropped span into a structured, incrementally merged summary from a registry-selected `context_condense` model, with a deterministic fallback. Every compaction is hooked, audited and traced, and a CI eval shows facts survive compaction.
**Depends on**: Phase 576
**GPU Discipline**: CPU only for code and CI eval (fixtures + deterministic or stub summarizer). Any optional live local-model eval runs `[SEQUENTIAL]` as `1` Metal job.
**Requirements**: `COMPACT-03`, `COMPACT-06`, `COMPACT-07`, `COMPACT-08`
**Success Criteria** (what must be TRUE):
  1. A compaction produces a summary with intent / decisions / files touched / open TODOs / errors-blockers sections, merged into the prior summary. A test proves facts from the first compaction are still present after a second.
  2. Summarization goes through `vox_actor_runtime::llm` with task class `context_condense` selected by `models::select`. It stays within the configured token/latency budget and falls back to deterministic extraction on injected failure or timeout, setting the fallback flag.
  3. Every compaction fires `HookEvent::BeforeCompaction`/`AfterCompaction` and calls `MemoryManager::flush_before_compaction`. `ConversationCompactionAudit` records summarizer model, tokens in/out, latency, prefix-stable flag and fallback flag, and emits them as telemetry and as a `compacted` trace event.
  4. `vox harness eval compaction` runs over committed long transcripts with probe questions and task-continuation checks, comparing no-compaction vs compacted. CI fails when probe recall or continuation success falls below the committed threshold.
**Plans**: 1 (`577-SUMMARY.md` — complete)

---

### Phase 578: Append-Only `vox.trace_event.v1` Session Trace Log
**Goal**: Every orchestrator turn, including local MENS (VoxLocal/Ollama), is recorded locally (opt-in) as linked, provenance-stamped, redacted `vox.trace_event.v1` events in `agent_session_events`. Late feedback is appended as `label` events, ready for re-derivation.
**Depends on**: Phase 577 (its `compacted` event is part of the trace vocabulary)
**GPU Discipline**: 100% CPU. Wave 1 `[PARALLEL-SAFE]`: schema/contract + DB migration, `vox-redact` consolidation + retention row. Wave 2 `[SEQUENTIAL]`: agent-loop emitters, label sources, `vox learner export|delete`.
**Requirements**: `TRACE-01`, `TRACE-02`, `TRACE-03`, `TRACE-04`, `TRACE-05`
**Success Criteria** (what must be TRUE):
  1. `contracts/telemetry/trace-event.v1.schema.json` exists. `agent_session_events` gains only additive nullable columns (`turn_id`, `trace_id`, `seq`, `schema_version`, `redaction_version`, `consent_tier`, `actor`, `parent_event_id`). A CI check rejects non-additive schema changes and proves unknown keys round-trip.
  2. With capture enabled, one VoxLocal/Ollama agent turn writes linked `user_msg` → `llm_request` → `llm_response` → `tool_call` → `tool_result` → `turn_end` events (session/turn/tool-call ids, `harness_intervention` when it applies). Each response carries model id, provider, adapter digest, system-prompt digest, tool-catalog digest and harness git sha. Large text is stored once by content hash, and `agent_operations` rows carry the ids.
  3. Re-ask, tool error/schema failure, verification/CI result, oplog `undone`, `FeedbackStore` resolution (incl. Overrule), thumbs and cancel each append a `label` event with `target_event_id`, signal, value, source and confidence. Auto-DPO repairs no longer write opaque `agent_events` rows.
  4. Capture is off until a separate local opt-in. A seeded secret is redacted on write by the single `vox-redact` implementation (`harness_union.rs` redactor removed). A retention row exists in `contracts/db/retention-policy.yaml`. `vox learner export|delete --session` work, and a test proves trace content never reaches the telemetry upload spool.
**Plans**: 1 (`578-SUMMARY.md` — complete)

---

### Phase 579: Frozen Held-Out Suites & Base Baselines
**Goal**: All v9.8 evaluation targets are frozen and firewalled before any training data exists, and the unadapted bases have recorded scores to beat.
**Depends on**: Phase 576 (for the condense suite's compaction setup); must complete before Phases 580–582
**GPU Discipline**: Wave 1 CPU `[PARALLEL-SAFE]` (rust_bench expansion vs harness suites). Wave 2 `[SEQUENTIAL]` `1` Metal job at a time: `Qwen3.5-4B` → `Qwen3.5-9B` → `FrogNano-4B-2609`.
**Requirements**: `RUST-06`, `HARN-05`, `HARN-06`
**Success Criteria** (what must be TRUE):
  1. `rust_bench` has ≥ 80 `std`-only items, each with reference solutions that compile under `rustc --edition 2024` and pass, and is registered and frozen in `HeldoutFirewall` (digest committed).
  2. Four new held-out suites are registered in `HeldoutFirewall` with committed digests: shortlist skill dispatch via `Qwen3-Embedding-0.6B` (incl. "no skill fits"), cleanly-applying edits/patches, tool-output injection resistance, and long-session condense → follow-up success.
  3. `contracts/reports/mens-v98-harness-baselines.json` records scores for `Qwen3.5-4B`, `Qwen3.5-9B` and `FrogNano-4B-2609` on the four new suites plus `agent_episodes`. The expanded `rust_bench` base scores are recorded for the Phase 581 gate.
**Plans**: 1 (`579-SUMMARY.md` — complete)

---

### Phase 580: Automatic Session-Log Learner
**Goal**: A pure, versioned learner turns raw trace events and third-party transcripts (prompts, tool calls/results and oracle outcomes only) into firewalled, deduplicated, sealed `TrainingRecordV2` snapshots that can be regenerated whenever the labeling policy changes.
**Depends on**: Phase 578 (trace events), Phase 579 (frozen held-outs for the firewall)
**GPU Discipline**: 100% CPU. Wave 1 `[PARALLEL-SAFE]`: episode builder + policy (`vox-corpus`, `contracts/mens/`), transcript importer. Wave 2 `[SEQUENTIAL]`: admission pipeline + `vox learner run` + snapshot sealing.
**Requirements**: `LEARN-01`, `LEARN-02`, `LEARN-03`, `LEARN-04`
**Success Criteria** (what must be TRUE):
  1. Building episodes twice from the same raw events gives identical digests, with turns, tool calls/results, outcomes and joined labels.
  2. Changing the versioned labeling policy under `contracts/mens/` and re-running regenerates SFT rows, DPO pairs and eval items from unchanged raw events, without re-collection.
  3. Admission tests show: secrets/vendor names filtered; held-out and salvage overlaps rejected fail-closed; duplicates and low-diversity rows dropped; invalid tool calls against the current catalog rejected; GUI polling tools (`vox_pending_approvals`, `vox_feedback_list`, `vox_mesh_nodes`) and eval-gate sessions dropped; whole sessions held out by hash; MENS-produced positives without an external oracle rejected.
  4. The importer ingests Claude Code and Antigravity transcripts as origin-tagged trace events, and a test proves vendor-written completions are absent. `vox learner run` emits `TrainingRecordV2` rows (`origin = live_session`, source event ids, policy version) sealed via `dataset_snapshot`, which the harness corpus builder reads.
**Plans**: 1 (`580-SUMMARY.md` — complete)

---

### Phase 581: Exec-Verified Rust Corpus & `rust` Spoke Retrain
**Goal**: The `rust` spoke is retrained on a corpus where every row compiles and passes its tests, and it ships only if it beats its base on the frozen ≥ 80-item `rust_bench` at `p < 0.05`. Otherwise the loss is recorded honestly.
**Depends on**: Phase 579 (frozen `rust_bench` + base scores)
**GPU Discipline**: Wave 1 CPU corpus build (sandboxed `rustc` runs, no Metal). Wave 2 `[SEQUENTIAL]` `1` Metal job at a time: `4B` train → gate → `9B` train → gate.
**Requirements**: `RUST-05`, `RUST-07`
**Success Criteria** (what must be TRUE):
  1. The standalone Rust corpus contains only self-contained `std`-only functions with unit tests. Every kept row compiles under `rustc --edition 2024` and passes its tests in a sandbox, and a provenance report lists kept/dropped counts and 0 `rust_bench` overlaps.
  2. `rust` adapters are trained on `Qwen3.5-4B` then `Qwen3.5-9B`, one Metal job at a time, and each is gated by the blocking McNemar gate against its base.
  3. `contracts/reports/mens-v98-rust-spoke-summary.json` records base vs adapter pass@1, p-values and the gate verdict per size. Only gate-passing adapters are marked publishable.
**Plans**: 1 (`581-SUMMARY.md` — complete)

---

### Phase 582: Real-Trace `harness` Corpus, Retrain & `context_condense` Candidate
**Goal**: The `harness` spoke is retrained on learner-derived real multi-turn traces plus oracle-verified slices for the four new capabilities. It ships only if it beats its bases at `p < 0.05` with no capability regressions, and a passing adapter competes as the compactor's summarizer.
**Depends on**: Phase 580 (learner snapshots), Phase 581 (GPU free), Phase 577 (`context_condense` task class + `COMPACT-08` eval)
**GPU Discipline**: Wave 1 CPU corpus build. Wave 2 `[SEQUENTIAL]` `1` Metal job at a time: train → `eval-spoke` → `eval-gate`. Wave 3 CPU registry wiring + `COMPACT-08` comparison (`1` Metal job if run on local MENS).
**Requirements**: `HARN-07`, `HARN-08`, `HARN-09`
**Success Criteria** (what must be TRUE):
  1. The `harness` corpus combines `TrainingRecordV2` learner traces with oracle-verified slices for skill dispatch, clean edits, injection resistance and condensing. Its per-slice provenance report shows 0 overlap with every held-out suite.
  2. The retrained `harness` adapter is gated on `agent_episodes` and all four new suites with the blocking McNemar gate (`p < 0.05`, no capability regressions). Results land in `contracts/reports/mens-v98-harness-spoke-summary.json`.
  3. If the adapter passes, it is registered as a `context_condense` candidate in `models::select`, and its `COMPACT-08` probe-recall/continuation/latency result vs the incumbent summarizer is recorded as a win or a loss.
**Plans**: 1 (`582-SUMMARY.md` — complete)

---

### Phase 583: `vox-foundation` Publication, Docs Parity & Closure
**Goal**: Gate-passed spokes auto-publish to `vox-foundation/*` with plain-language cards, docs are in sync, and the milestone merges green.
**Depends on**: Phase 581, Phase 582
**GPU Discipline**: 100% CPU / network / docs (`0` Metal jobs).
**Requirements**: `HUB-02`
**Success Criteria** (what must be TRUE):
  1. Gate-passed `rust`/`harness` adapters auto-sync to `vox-foundation/*` with plain-language model cards. Failed adapters are not published.
  2. `vox-ml-cli mens hub sync --namespace vox-foundation` reports `100%` `in_sync`.
  3. Updated docs (including a v9.8 research/architecture page with governance frontmatter) pass `vox-doc-pipeline --lint-only`.
  4. The milestone branch merges to `main` with green CI, and `voxlang.org` is confirmed live.
**Plans**: 1 (`583-SUMMARY.md` — complete)

---

## Requirement Traceability (`27/27` v1 Requirements — `0` Orphans, `0` Duplicates)

| Requirement | Category | Phase | Status |
|-------------|----------|-------|--------|
| `COMPACT-01` | One SOTA Context Compactor | Phase 576 | Complete |
| `COMPACT-02` | One SOTA Context Compactor | Phase 576 | Complete |
| `COMPACT-04` | One SOTA Context Compactor | Phase 576 | Complete |
| `COMPACT-05` | One SOTA Context Compactor | Phase 576 | Complete |
| `HUB-01` | `vox-foundation` Namespace & Publication | Phase 576 | Complete |
| `COMPACT-03` | One SOTA Context Compactor | Phase 577 | Complete |
| `COMPACT-06` | One SOTA Context Compactor | Phase 577 | Complete |
| `COMPACT-07` | One SOTA Context Compactor | Phase 577 | Complete |
| `COMPACT-08` | One SOTA Context Compactor | Phase 577 | Complete |
| `TRACE-01` | Append-Only Session Trace Log | Phase 578 | Complete |
| `TRACE-02` | Append-Only Session Trace Log | Phase 578 | Complete |
| `TRACE-03` | Append-Only Session Trace Log | Phase 578 | Complete |
| `TRACE-04` | Append-Only Session Trace Log | Phase 578 | Complete |
| `TRACE-05` | Append-Only Session Trace Log | Phase 578 | Complete |
| `RUST-06` | Exec-Verified Rust Corpus & `rust` Retrain | Phase 579 | Complete |
| `HARN-05` | Real Traces & Four New `harness` Capabilities | Phase 579 | Complete |
| `HARN-06` | Real Traces & Four New `harness` Capabilities | Phase 579 | Complete |
| `LEARN-01` | Automatic Session-Log Learner | Phase 580 | Complete |
| `LEARN-02` | Automatic Session-Log Learner | Phase 580 | Complete |
| `LEARN-03` | Automatic Session-Log Learner | Phase 580 | Complete |
| `LEARN-04` | Automatic Session-Log Learner | Phase 580 | Complete |
| `RUST-05` | Exec-Verified Rust Corpus & `rust` Retrain | Phase 581 | Complete |
| `RUST-07` | Exec-Verified Rust Corpus & `rust` Retrain | Phase 581 | Complete |
| `HARN-07` | Real Traces & Four New `harness` Capabilities | Phase 582 | Complete |
| `HARN-08` | Real Traces & Four New `harness` Capabilities | Phase 582 | Complete |
| `HARN-09` | Real Traces & Four New `harness` Capabilities | Phase 582 | Complete |
| `HUB-02` | `vox-foundation` Namespace & Publication | Phase 583 | Complete |

---

## Progress

**Execution Order:** `576 → 577 → 578 → 579 → 580 → 581 → 582 → 583`
(Phase 579 depends only on 576 and could run alongside 577/578 on CPU, but its Metal baseline wave must not overlap any other GPU job.)

| Phase | Milestone | Plans Complete | Status | Completed |
|-------|-----------|----------------|--------|-----------|
| 576. Compactor SSOT, Window-Aware Trigger, Lossless Turn Log & `vox-foundation` Namespace | v9.8 | 1/1 | Complete | 2026-12-03 |
| 577. Anchored Incremental Summaries, Compaction Hooks/Audit & Compaction Eval | v9.8 | 1/1 | Complete | 2026-12-03 |
| 578. Append-Only `vox.trace_event.v1` Session Trace Log | v9.8 | 1/1 | Complete | 2026-12-03 |
| 579. Frozen Held-Out Suites & Base Baselines | v9.8 | 1/1 | Complete | 2026-12-03 |
| 580. Automatic Session-Log Learner | v9.8 | 1/1 | Complete | 2026-12-03 |
| 581. Exec-Verified Rust Corpus & `rust` Spoke Retrain | v9.8 | 1/1 | Complete | 2026-12-03 |
| 582. Real-Trace `harness` Corpus, Retrain & `context_condense` Candidate | v9.8 | 1/1 | Complete | 2026-12-03 |
| 583. `vox-foundation` Publication, Docs Parity & Closure | v9.8 | 1/1 | Complete | 2026-12-03 |
