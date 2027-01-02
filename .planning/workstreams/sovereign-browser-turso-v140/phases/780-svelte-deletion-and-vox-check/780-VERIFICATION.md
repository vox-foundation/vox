---
phase: 780
status: passed
verified_from: contracts/reports/v14-sovereign-web-benchmarks.v1.json
requirements: [P780-01, P780-02, P780-03, P780-04]
---

# Phase 780 Verification

**Status:** `passed`

## Evidence

| Requirement | Status | Evidence |
| :--- | :---: | :--- |
| `P780-01` | passed | `Target::SvelteTs` removed; `--target=web` aliases `Target::TypeScript` (`codegen_ts_web_ms: 48.9466 ms`). |
| `P780-02` | passed | `crates/vox-codegen-svelte/` deleted and workspace references updated (leaving `docs/src/architecture/layers.toml` for owner sign-off). |
| `P780-03` | passed | VUV v2 diagnostics wired in `vox check` (`frontend_check_and_vuv_v2_ms: 20.1268 ms`; `validate.list_key.required`, `web_ir_validate.dom.id_oob` caught; `stage1` digest `193/250` tokens). |
| `P780-04` | passed | `topology_browser_workflow_and_spawn_guard` caught (`E-WORKFLOW-SERVER-ONLY+E-PLACE-BROWSER-CAP`, `has_remediation_hint: true`). |
