---
phase: 571
plan: 571-01..571-04
status: completed
completed_at: "2026-12-01T09:40:00Z"
requirements: [SPOKE-01, SPOKE-02, SPOKE-03, SPOKE-04]
---

# Phase 571 Summary: Truthful 3-Axis Stamping, XML/JSON Tool-Call Parity & Live Spoke Gate Engine

## Completed Work

1. **571-01 — 3-Axis Provenance Stamping & Domain Profiles (`SPOKE-01`):**
   - Renamed `lane:` -> `backend:` in `contracts/mens/memory-model.v1.yaml` with backward-compatible `#[serde(alias = "lane")]` in `crates/vox-populi/src/mens/tensor/memory_model.rs`.
   - Added 7 additive `#[serde(default)]` 3-axis fields (`backend`, `spoke`, `spokes`, `data_slice_histogram`, `verification_histogram`, `truncated_rows`, `prompt_trimmed_rows`) to both `TrainingManifest` structs (`vox-plugin-mens-candle-core/src/manifest.rs`, `vox-populi/src/mens/tensor/manifest/{mod.rs,part_build.rs,tests.rs}`) and `AdapterCard` (`vox-populi/src/mens/tensor/adapter_card.rs`, plus `provenance_attribution_required` and `pipeline_dispatch.rs`).
   - Marked non-QLoRA profiles (`rocks`, `research`, `populi-meta`, `research-expert`) as `mode: retrieval_only` in `mens/config/domain-profiles.yaml`, validated in `domain_profiles.rs`, and wired `resolve_attribution_required` in `execution_planner.rs`.
   - Retained `default_spoke: vox-lang` in `mens/config/hub-cards.yaml` as legacy fallback (required by `#[serde(deny_unknown_fields)]` in `hub_card/config.rs`).

2. **571-02 — XML/JSON Tool-Call Parity & 22 Salvage Cases (`SPOKE-02`):**
   - Unified post-`</think>` `answer_region` scoping, unclosed-think truncation detection (`hit_max_tokens_in_think`), and JSON-Schema-guided XML `<parameter=K>V</parameter>` scalar/string coercion (`coerce_args_to_schema` / `parse_tool_call_with_catalog`) across `crates/vox-eval/src/episode.rs`, `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/salvage_and_stream.rs`, and `crates/vox-corpus/src/corpus/eval_agentic_metrics.rs`.
   - Expanded `mens/data/agent_episodes/salvage-cases.v1.jsonl` from `12` to **`22`** cases (`sc_13..sc_22`), all passing in both `vox-eval` and `vox-orchestrator-mcp` (`salvage_cases_agree`).

3. **571-03 — 40-Item Offline `rust_bench` & 8-Suite `HeldoutFirewall` (`SPOKE-03`):**
   - Expanded `mens/data/rust_bench/items.v1.jsonl` from `12` to **`40`** offline `std`-only Rust 2024 tasks (`rust_13..rust_40`), all independently verified with `rustc --edition 2024 --test`.
   - Upgraded `crates/vox-corpus/src/corpus/rust_bench.rs` with `extract_candidate_code` (`<think>` + ```` ```rust ```` fence stripping), lex-aware `scan_forbidden` (ignores comments/strings/benign idents), shared `default_shared_target_dir()`, and RAII `ScopedTempDir`.
   - Added `HeldoutFirewall::load_all_spoke_suites(repo_root)` in `crates/vox-corpus/src/corpus/v7/decontaminate.rs` covering all 8 suites (`6` `v9.6` suites + `rust_bench` + `agent_episodes`), failing closed if missing or empty.

4. **571-04 — Live Checkpointed `eval-spoke` & Blocking Multi-Spoke `eval-gate` (`SPOKE-01`, `SPOKE-03`, `SPOKE-04`):**
   - Stamped 3-axis fields, histograms, and `provenance_attribution_required` in `train_arm.rs` and `train_record.rs`.
   - Implemented live checkpointed `vox mens eval-spoke` (`crates/vox-ml-cli/src/commands/mens/eval_spoke.rs`, exposed via `mens_tail_subcommands.rs` / `dispatch.rs`) backed by `with_backend_timed` (Phase `570` prefix-KV cache), `.ckpt.jsonl` resume checkpoints, direct `<|im_start|>user\n<tool_response>...</tool_response><|im_end|>\n` multi-turn ChatML turns, `agent_episodes` (`72`), `rust_bench` (`40`), and offline `salvage` (`22`).
   - Generalized `eval_gate/{run_gate.rs,check_run.rs,leakage.rs}` across all 5 trained spokes (`vox-lang`, `rust`, `harness`, `tool-selection`, `argument-generation`), writing per-spoke `gate_receipt.<spoke>.json` and `spoke_gates.json`, enforcing fail-closed 8-suite decontamination (`HeldoutFirewall::load_all_spoke_suites`), and flipping `mens/config/eval-gates-rust.yaml` and `mens/config/eval-gates-agents.yaml` to `block: true, require_report: true`.

## Verification
- `cargo test -p vox-eval --lib episode`: **9 passed; 0 failed**
- `cargo test -p vox-corpus --lib rust_bench`: **9 passed; 0 failed; 1 ignored**
- `cargo test -p vox-corpus --lib eval_agentic_metrics`: **6 passed; 0 failed**
- `cargo test -p vox-plugin-mens-candle-core --lib manifest`: **4 passed; 0 failed**
- `cargo test -p vox-populi --features mens --lib mens::tensor`: **219 passed; 0 failed; 1 ignored**
- `cargo test -p vox-orchestrator-mcp --lib salvage_and_stream`: **5 passed; 0 failed**
- `cargo test -p vox-ml-cli --lib commands::mens::`: **170 passed; 0 failed; 2 ignored**
- `cargo test -p vox-ml-cli --features gpu --lib commands::mens::`: **380 passed; 0 failed; 4 ignored**
- Zero `Cargo.lock`, `layers.toml`, or `crate-edges.allow.v1.json` changes.
