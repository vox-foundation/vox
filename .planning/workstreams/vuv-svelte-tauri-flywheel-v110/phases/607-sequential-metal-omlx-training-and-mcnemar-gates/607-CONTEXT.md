# Phase 607 Context: Sequential Metal/oMLX Training & McNemar `p < 0.05` Gates

- **Workstream:** `vuv-svelte-tauri-flywheel-v110` (`v11.0`)
- **Requirements:** `SPOKE-03`, `SPOKE-04`
- **Dependencies:** Phases 604, 605, 606 (all sealed complete; `16` held-out suites frozen in `HeldoutFirewall`)
- **Hardware & Cost Discipline (`A4`):**
  - Strictly `[SEQUENTIAL]` `1` Apple Silicon Metal GPU workload at a time (`oMLX` preflighted before Candle training).
  - Pre-GPU CPU corpus extraction, oracle verification, `16`-suite `HeldoutFirewall` decontamination (`0` leaks), mix wiring, MLX export test verification, and McNemar statistical gate unit tests execute first; multi-hour Metal QLoRA training **STOPS at the `A4` `ask_question` gate** for explicit user confirmation.

## Scope

1. **Oracle-Verified & Decontaminated `v11.0` Corpora (`SPOKE-03`, `SPOKE-04`):**
   - `vox-lang` (`mens/data/mix_sources/v11_vox_lang_vuv2.jsonl`, `lane: vox_codegen`): VUV v2 30-primitive authoring, `@live`/`@cache`/typed `routes` `search:` patterns, and `examples/forbidden/` error-to-fix DPO pairs (`chosen` verified via `verify_vox_admission` + `validate_web_ir_with_metrics`).
   - `vox-arch` (`mens/data/mix_sources/v11_vox_arch_rust.jsonl`, `lane: vox_rust_authoring`): `vox-crypto`, Clavis `vox_secrets`, `vox-db`, `vox_actor_runtime::llm`, `layers.toml`, Tauri 2 typed IPC/`Channel<T>`, and Candle-Metal buffer discipline (`syn::parse_file` + `verify_rust_roundtrip`).
   - `ui-interop` (`mens/data/mix_sources/v11_ui_interop_arm_b.jsonl`, `lane: vox_ui_interop`): Svelte 5 runes, Tauri 2 IPC/ACL, Tailwind v4 `@theme`, `.mjs` ESM guards, and TSX/Svelte -> `.vox` VUV v2 translations.
   - All rows verified clean (`0` overlaps) against all `16` frozen suites loaded by `HeldoutFirewall::load_all_spoke_suites(repo_root)`.

2. **Paired McNemar `p < 0.05` Gate & Summary Schema (`SPOKE-03`, `SPOKE-04`):**
   - Exact paired two-sided McNemar test over discordant pairs (`b = baseline_only_pass`, `c = candidate_only_pass`), blocking promotion unless `c > b`, `p < 0.05`, and `collateral_delta >= 0.0`.
   - Target summary artifact upon GPU completion: `contracts/reports/mens-v11-spoke-summary.json`.
