---
phase: 571
name: "Truthful 3-Axis Stamping, XML/JSON Tool-Call Parity & Live Spoke Gate Engine"
milestone: v9.7
workstream: mens-spokes-and-prefix-eval-v97
requirements: [SPOKE-01, SPOKE-02, SPOKE-03, SPOKE-04]
waves: 2
---

# Phase 571 Plan: Truthful 3-Axis Stamping, XML/JSON Tool-Call Parity & Live Spoke Gate Engine

## Wave 1 (`[PARALLEL-SAFE]`, 100% File-Disjoint)
- **571-01 (`3-Axis Manifests, Domain Profiles & Memory Model`):**
  - `contracts/mens/memory-model.v1.yaml` (`lane:` -> `backend:` with `#[serde(alias = "lane")]`)
  - `crates/vox-plugin-mens-candle-core/src/{config.rs,manifest.rs}`
  - `crates/vox-populi/src/mens/tensor/{memory_model.rs,domain_profiles.rs,spoke_validate.rs,training_config.rs,manifest/mod.rs,adapter_card.rs,execution_planner.rs}`
  - `mens/config/{domain-profiles.yaml,hub-cards.yaml}` (`mode: retrieval_only` on non-QLoRA profiles; `provenance_attribution_required` resolved from `spoke_base_resolver::resolve_license_class`)
- **571-02 (`XML/JSON Tool Parity & >= 20 Salvage Cases`):**
  - `crates/vox-eval/src/episode.rs` (`answer_region` post-`</think>` scoping + JSON-Schema scalar coercion for unquoted XML `<parameter=k>v</parameter>`)
  - `crates/vox-orchestrator-mcp/src/chat_tools/chat/agent_loop/salvage_and_stream.rs`
  - `crates/vox-corpus/src/corpus/eval_agentic_metrics.rs`
  - `mens/data/agent_episodes/salvage-cases.v1.jsonl` (`12` -> `>= 20` multi-dialect cases)
- **571-03 (`>= 40`-Item Offline `rust_bench`, Lex Sandbox & 7-Suite Firewall`):**
  - `crates/vox-corpus/src/corpus/rust_bench.rs` (`<think>` + ```` ```rust ```` fence stripping, lex-aware `scan_forbidden`, shared `CARGO_TARGET_DIR`)
  - `crates/vox-corpus/src/training/decontaminate.rs` (register `rust_bench` + `agent_episodes` in `HeldoutFirewall`)
  - `mens/data/rust_bench/items.v1.jsonl` (expand `12` -> `>= 40` offline `std`-only `rustc --edition 2024` tasks with unit-test harnesses)

## Wave 2 (`[SEQUENTIAL]`, `vox-ml-cli` Live `eval-spoke` & Blocking Multi-Spoke `eval-gate`)
- **571-04:** Wire 3-axis stamping into `train_arm.rs`/`train_record.rs`/`size_train.rs`, wire live checkpointed `MlBackend` inference (with `<|im_start|>user\n<tool_response>...` ChatML turns + Phase `570` prefix-KV cache) into `eval_spoke.rs` for `agent_episodes` (`72`) and `rust_bench` (`>= 40`), generalize `eval_gate/{mod.rs,run_gate.rs,check_run.rs}` across all trained spokes (removing silent `.filter(|(_, p)| p.is_file())`), flip `eval-gates-{rust,agents}.yaml` to `block: true, require_report: true`, and verify all crate tests green.
