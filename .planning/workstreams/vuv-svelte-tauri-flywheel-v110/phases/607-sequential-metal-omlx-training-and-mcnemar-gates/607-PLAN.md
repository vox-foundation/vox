# Phase 607 Plan: Sequential Metal/oMLX Training & McNemar `p < 0.05` Gates

## Wave 1: Pre-GPU Corpora, Firewall Zero-Leak Proof & Gate Evaluators (CPU)
- [ ] Implement `crates/vox-corpus/src/corpus/v11_spoke_corpora.rs` (re-exported from `corpus/mod.rs`) building and 100% oracle-verifying `v11_vox_lang_vuv2.jsonl`, `v11_vox_arch_rust.jsonl`, and `v11_ui_interop_arm_b.jsonl` with `0` hits across all `16` `HeldoutFirewall` suites.
- [ ] Implement exact McNemar `p < 0.05` evaluator + `MensV11SpokeSummaryReport` schema + negative/positive unit tests.
- [ ] Wire new mix sources in `mens/config/mix-vox-lang.yaml`, `mens/config/mix-rust.yaml`, and `mens/config/mix-ui-interop.yaml` while passing `spoke_policy_guard`.
- [ ] Verify WebIR compliance across all `.vox` rows in `v11_vox_lang_vuv2.jsonl` + `mlx_export` (`vox-plugin-mens-candle-core`) + `preflight` (`vox-ml-cli --features gpu`).

## Wave 2: `A4` Confirmation Gate (STOP BEFORE GPU TRAINING)
- [ ] Stop via `ask_question` presenting verified row counts, `0`-leak `HeldoutFirewall` receipt, and Metal GPU sequential training confirmation before executing `vox-lang` -> `vox-arch` -> `ui-interop` QLoRA runs.
