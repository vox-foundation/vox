---
phase: 780
slug: svelte-deletion-and-vox-check
workstream: sovereign-browser-turso-v140
milestone: v14.0
status: passed
---

# Phase 780 Context — Delete `vox-codegen-svelte` & Wire VUV v2 + Topology Guards into `vox check`

## Goal

Eliminate the parallel `Target::SvelteTs` (`vox-codegen-svelte`) emitter, alias `--target=web` to unified React 19 (`Target::TypeScript`), and wire VUV v2 diagnostics plus `Vox.toml` `[deploy] topology` guards into `vox check` and `vox check --for-llm`.

## Requirements Covered

- `P780-01`: Remove `Target::SvelteTs` from `vox-compiler/src/target.rs` (`Target::ALL.len() == 4`), alias `"web"` -> `Target::TypeScript` in `Target::from_id`, and remove `svelte_ts` from `feature_matrix.rs`.
- `P780-02`: Remove `crates/vox-codegen-svelte/`, `codegen_svelte` re-export, `codegen_svelte5_test.rs`, and `BuildTargetArg::SvelteTs` (replaced by `BuildTargetArg::Web` / `--target=web`); update `Cargo.toml`, `spoke-scope-policy.v1.yaml`, `_frozen.md`, and codegen profile modules.
- `P780-03`: Wire `project_bundle_from_hir`, optional ancestor `vox.tokens.json` (`TokenRegistry`), and `EmissionProfile::for_target(Target::TypeScript).web_ir_as_diagnostics` into `vox-cli-research/src/pipeline.rs`.
- `P780-04`: Load ancestor `Vox.toml` `[deploy] topology` during `vox check` and emit `E-WORKFLOW-SERVER-ONLY` and `E-PLACE-BROWSER-CAP` on browser-only topologies (`local-first`, `ephemeral`).

## Constraints

- Path A Lean scope: keep `docs/src/architecture/layers.toml` untouched (propose `projection-bundle-svelte-emit-boundary` removal for owner sign-off).
- Target isolation: `VOX_ISOLATED_TARGET=1 VOX_WORKSTREAM=sovereign-browser-turso-v140`.
