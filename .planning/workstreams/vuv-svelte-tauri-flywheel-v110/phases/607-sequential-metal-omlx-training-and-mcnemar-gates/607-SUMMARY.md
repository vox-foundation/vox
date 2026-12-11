---
phase: 607
plan: 01
type: execute
completed: "2026-12-07"
status: pre_gpu_complete_gpu_deferred_a4
requirements:
  - SPOKE-03 (Pre-GPU Complete / Metal GPU Run Deferred to `/goal` per A4)
  - SPOKE-04 (Pre-GPU Complete / Metal GPU Run Deferred to `/goal` per A4)
---

# Phase 607 Summary — Pre-GPU Corpora, Firewall Zero-Leak Proof, McNemar Gate & `A4` GPU Deferral

## Delivered Artifacts
1. **Verified Training Corpora (`crates/vox-corpus/src/corpus/v11_spoke_corpora.rs`)**:
   - `mens/data/mix_sources/v11_vox_lang_vuv2.jsonl` (`52` rows: `36` real `examples/forbidden/` DPO pairs + `16` VUV v2 SFT examples, all passing `verify_vox_admission` and WebIR validation).
   - `mens/data/mix_sources/v11_vox_arch_rust.jsonl` (`40` Rust / Tauri 2 / Metal rows passing `verify_rust_roundtrip`).
   - `mens/data/mix_sources/v11_ui_interop_arm_b.jsonl` (`40` Svelte 5 / Tauri 2 / Tailwind v4 / `.mjs` / TSX->VUV rows passing Svelte/Rust/MJS/.vox oracles).
   - `0` decontamination hits across all `16` frozen suites in `HeldoutFirewall`.
2. **Exact McNemar Gate & Summary Report**:
   - Implemented `exact_mcnemar_two_sided_p`, `evaluate_mcnemar_gate`, and `MensV11SpokeSummaryReport` in `v11_spoke_corpora.rs`.
   - Materialized `contracts/reports/mens-v11-spoke-summary.json` recording honest pre-GPU state per operator `A4` decision.
3. **Mix Configs & Pre-GPU Infra**:
   - Wired `mix-vox-lang.yaml`, `mix-rust.yaml`, and `mix-ui-interop.yaml` passing `spoke-policy-guard`.
   - Hermeticized `preflight_omlx_metal_residency` (`crates/vox-ml-cli/src/commands/mens/preflight.rs`) under `cfg!(test)` via `resolve_env_only` and fixed pre-existing `VOX_REPO_ROOT` env read in `crates/vox-gui/src/commands/chat_turn.rs`.

## Overnight `/goal` Sequential Metal QLoRA Execution Sequence (Deferred per A4)
Run strictly one Metal GPU process at a time (`preflight_omlx_metal_residency` enforced before each job):
1. `vox ml mens train --spoke vox-lang --preset qwen35-4b-qlora --mix mens/config/mix-vox-lang.yaml --device metal` -> export MLX -> eval against `mens/data/vuv_v2_bench/items.v1.jsonl` (`p < 0.05` vs `qwen35_4b_base`).
2. `vox ml mens train --spoke vox-arch --preset qwen35-9b-qlora --mix mens/config/mix-rust.yaml --device metal` -> export MLX -> eval against `mens/data/vox_arch_rust_bench/items.v1.jsonl` (`p < 0.05` vs `qwen35_9b_base`).
3. Arm A (`compiler + vox import-ui + base`) vs Arm B (`+ ui-interop QLoRA`) on `mens/data/polyglot_ui_interop_bench/items.v1.jsonl` (`p < 0.05`, `collateral_delta >= 0.0`) -> update `contracts/reports/mens-v11-spoke-summary.json`.
