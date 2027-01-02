---
phase: 780
plan: 01
status: passed
requirements: [P780-01, P780-02, P780-03, P780-04]
---

# Phase 780-01 Summary — Svelte Deletion & `vox check` Wiring

## Outcomes

- **`P780-01` & `P780-02`**: Removed `Target::SvelteTs` (`Target::ALL.len() == 4`), aliased `"web"` -> `Target::TypeScript`, stripped `svelte_ts` from `feature_matrix.rs`, deleted `crates/vox-codegen-svelte/`, and switched CLI target args to `BuildTargetArg::Web` (`--target=web`).
- **`P780-03`**: Wired `project_bundle_from_hir`, optional ancestor `vox.tokens.json` (`TokenRegistry`), and `EmissionProfile::for_target(Target::TypeScript).web_ir_as_diagnostics` into `vox-cli-research/src/pipeline.rs` (`vox check` and `--for-llm`).
- **`P780-04`**: Added `Vox.toml` `[deploy] topology` loading in `vox check` emitting `E-WORKFLOW-SERVER-ONLY` and `E-PLACE-BROWSER-CAP` on browser-only topologies (`local-first`, `ephemeral`).

## Benchmark Evidence (`contracts/reports/v14-sovereign-web-benchmarks.v1.json`)

- `compile_time_catch_ratio`: `topology_browser_workflow_and_spawn_guard` caught (`E-WORKFLOW-SERVER-ONLY+E-PLACE-BROWSER-CAP`), `vuv_keyless_for_list` caught (`validate.list_key.required`), `vuv_web_ir_dom_id_oob` caught (`web_ir_validate.dom.id_oob`).
- `compile_and_bundle_latency_ms`: `frontend_check_and_vuv_v2_ms` = `20.1268 ms`, `projection_bundle_ms` = `0.2208 ms`.
- `llm_efficacy_contract`: `measured_stage1_cv_digest_tokens` = `193` (cap `250`).
