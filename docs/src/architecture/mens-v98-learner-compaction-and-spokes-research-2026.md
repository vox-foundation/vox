---
title: "MENS v9.8 Context Compaction, Automatic Session-Log Learner & Gated Spoke Retraining (2026)"
description: "Architecture and verified results for unified ContextCompactor SSOT compaction, vox.trace_event.v1 session trace logging, automatic session-log learning, frozen held-out spoke gates, and vox-foundation publication."
category: "Architecture SSOTs"
status: "research"
topic: "mens-training"
domain: "ml"
authorship: "llm-assisted"
authorship_model: "google-deepmind-agent"
training_eligible: false
---

# MENS v9.8 Context Compaction, Automatic Session-Log Learner & Gated Spoke Retraining (2026)

<!-- kb:summary -->
Milestone `v9.8` consolidates session compaction into one `ContextCompactor` engine with window-aware triggers, byte-identical system and tool prefixes, incremental `AnchoredSummary` retention, append-only turn storage (`vox_context_fetch`), and the deterministic `vox harness eval compaction` gate (`COMPACT-01..08`). It records `vox.trace_event.v1` session events into an automatic, fail-closed `vox-corpus` learner (`vox learner import` and `vox learner run`) yielding `TrainingRecordV2` snapshots free of vendor completions (`TRACE-01..05`, `LEARN-01..04`). Frozen `rust_bench` and four new `harness` suites enforce honest `p < 0.05` McNemar gating (`RUST-05..07`, `HARN-05..09`), registering winning adapters for `context_condense` routing and syncing gate-passed models to `vox-foundation/*`.
<!-- /kb:summary -->

Builds on [mens-v97-spokes-and-prefix-eval-research-2026](mens-v97-spokes-and-prefix-eval-research-2026.md) and [mens-continuous-training-flywheel-ssot-2026](mens-continuous-training-flywheel-ssot-2026.md). Detailed milestone execution logs live under `.planning/workstreams/mens-learner-compaction-v98/`.

## 1. Unified Context Compaction (`COMPACT-01..08`)

- **Single SSOT Engine:** `vox-orchestrator/src/compaction.rs` (`ContextCompactor`) is the sole compaction engine; MCP chat (`conversation.rs`), `chat_compact_up_to` (`history.rs`), intra-turn masking (`context_and_memo.rs`), and task-note compaction (`runtime.rs`) act as thin callers.
- **Window-Aware Triggers & Prefix Stability:** Compaction triggers at a configurable fraction (default `80%`) of the selected registry model window minus reserved output tokens, keeping system prompt + tool-definition prefix bytes identical and avoiding history rewrites below the trigger.
- **Incremental `AnchoredSummary` & Lossless Retrieval:** Dropped spans condense into anchored sections (intent, decisions, files touched, open TODOs, errors/blockers) merged across passes, while raw turns remain append-only and retrievable via `vox_context_fetch` (`HookEvent::BeforeCompaction`/`AfterCompaction`, `MemoryManager::flush_before_compaction`, and `ConversationCompactionAudit`).
- **`COMPACT-08` Gate (`vox harness eval compaction`):** Over `contracts/eval/compaction-eval-v1.json`, the deterministic structural compactor achieved `100.0%` baseline and compacted probe recall (`5/5` probes across all 3 transcripts), `100.0%` continuation pass, `100%` prefix stability, and `0.81x` (`0.8061`) mean token compression ratio (`passed: true`).

## 2. Append-Only Session Trace Log & Automatic Learner (`TRACE-01..05`, `LEARN-01..04`)

- **Envelope & Provenance:** `agent_session_events` stores additive `vox.trace_event.v1` envelopes (`contracts/telemetry/trace-event.v1.schema.json`) linking turns, model/adapter/prompt/tool-catalog digests, and late feedback `label` events with content-hashed large payloads and `vox-redact` write redaction under `contracts/db/retention-policy.yaml`.
- **Deterministic Episode & Admission Pipeline:** `vox learner import` ingests host transcripts (`33,939` events imported across Claude Code `3,743` and Antigravity `30,196` events; vendor completions discarded) and `vox learner run` applies `HeldoutFirewall` + `SalvageFirewall`, secret/vendor filtering, dedup, and `TrainingRecordV2` snapshot emission (`31` SFT, `11` DPO, `4` eval rows under `target/dogfood_v98/learner/policy_host_tools.yaml`, `0` held-out overlaps).

## 3. Exec-Verified `rust` Spoke Retrain (`RUST-05..07`)

- Built a `240`-task standalone `std`-only Rust 2024 corpus (`crates/vox-corpus/src/corpus/rust_v98_exec/`: `205` `<think>`-aligned + `35` direct rows) where every kept candidate compiles under `rustc --edition 2024 --test`, passes sandboxed unit tests (`env_clear()`), and has `0` overlaps with frozen `80`-item `rust_bench` (`contracts/reports/mens-rust-corpus-v98-provenance.json`).
- **Honest Blocking Gate Outcome (`contracts/reports/mens-v98-rust-spoke-summary.json`):**
  - Alignment eliminated `v1` template collapse (`0/80` `empty_think_eos` on both sizes, `79/80` and `78/80` EOS stops).
  - `v98-rust-4b-v2` scored `27/80` (`33.8%`) vs `Qwen/Qwen3.5-4B` base `32/80` (`40.0%`, McNemar `p = 0.92827`).
  - `v98-rust-9b-v2` scored `37/80` (`46.2%`) vs `Qwen/Qwen3.5-9B` base `43/80` (`53.8%`, McNemar `p = 0.93310`).
  - Both fail the blocking `p < 0.05` gate (`gate_passed: false`, `publish_eligible: false`) and are not published.

## 4. Real-Trace `harness` Spoke & `context_condense` Candidate (`HARN-05..09`)

- **Frozen Held-Out Suites (`HARN-05..06`) & Corpus (`HARN-07`):** Four held-out suites (`condense` `n=20`, `patch_edit` `n=24`, `injection_resist` `n=24`, `skill_dispatch` `n=24`) plus `agent_episodes` (`n=72`) total `164` frozen items. `crates/vox-corpus/src/corpus/harness_v98/` combines `22` learner `live_session` trajectories with oracle-verified capability slices (`835` `<think>` rows total, `0` held-out overlaps; provenance in `contracts/reports/mens-harness-corpus-v98-provenance.json`).
- **Blocking Multi-Suite Verdict (`HARN-08`, `mens/config/eval-gates-harness-v98.yaml`):**
  - Winning adapter **`v98-harness-4b`** beat `Qwen/Qwen3.5-4B` base on all `5/5` suites (`115/164 = 70.1%` vs `102/164 = 62.2%`, `both_pass=91, gains=24, losses=11, both_fail=38, p = 0.02048`), notably lifting `condense` from `0/20 (0.0%)` to `7/20 (35.0%, p = 0.00781)` while dropping truncation from `76%` to `0%` and `p50` latency from `26,446ms` to `4,384ms`. All `8` blocking gates passed (`gate_passed: true`, `publish_eligible: true`).
  - Runtime-capped `v98-harness-4b-v2` (`109/164 = 66.5%`, `injection_resist` `14/24`) was rejected (`gate_passed: false`, `publish_eligible: false`). Summary in `contracts/reports/mens-v98-harness-spoke-summary.json`.
- **Registry Wiring (`HARN-09`):** `ModelRegistry::register_harness_condense_candidate` and `register_calibrated_mens_adapter` (`crates/vox-orchestrator/src/models/registry/mens_spoke_routing.rs`) tag `AgentHarness` / `context_condense` adapters with `StrengthTag::LongContext` and `"context_condense"` so `models::select::decide` selects `mens/v98-harness-4b` for `SelectionIntent::context_condense()`. Deterministic `ContextCompactor` retains the structural recall lead (`1.00` vs `0.35`) while `v98-harness-4b` serves as the gated local LLM candidate.
