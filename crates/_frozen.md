# Workspace freeze policy

The crate set under `crates/` is frozen as of 2026-12-17 (v11.8). Enforced by
`vox-arch-check` Rule 21 (`crates/vox-arch-check/src/crate_freeze.rs`, tested in
`crates/vox-arch-check/tests/crate_freeze.rs`).

## Rule

- A `crates/<name>/` directory that contains a `Cargo.toml` must be a `[crates]`
  row in `docs/src/architecture/layers.toml`, or an entry in
  `contracts/ci/crate-freeze-allowlist.v1.json` that names an existing ADR under
  `docs/src/adr/`. Anything else fails `cargo run -p vox-arch-check`.
- A new crate needs an accepted ADR first. The ADR says why a module in an
  existing crate will not do, which layer it sits in, and what it costs to build.
  Adding a `layers.toml` row without one is a review failure even though the
  check cannot tell.
- Prefer a module in the crate that already owns the area. First-party compile is
  about 9% of build time, so small crates buy almost nothing and each one adds
  SSOT rows (layers.toml, where-things-live.md, crate-edges, crate-graph,
  workspace-hack).
- Directories without a `Cargo.toml` are not crates and are ignored:
  `vox-codegen-ts/src` is a source tree compiled inside `vox-codegen` via `#[path]`; `vox-plugin-skill-*` are skill data.

## Retired in v11.8

| Crate | Now |
| --- | --- |
| `vox-codegen-ts` | source-only, compiled as `vox_codegen::codegen_ts`; tests in `vox-codegen/tests/` |
| `vox-codegen-svelte` | deleted in v14.0 Path A (unified on React 19 + Fine-Grained Signals via `Target::TypeScript` / `--target=web`) |
| `vox-tauri-codegen` | `vox_codegen::tauri_codegen` |
| `vox-orchestrator-test-helpers` | deleted (no users) |
| `vox-orchestrator-driver` | `vox_cli_core::orchestrator_driver` |
| `vox-cli-contracts` | `vox_cli_ci::cli_contracts` |
| `vox-language-surface` | `vox_grammar_export::language_surface` (re-exported as `vox_compiler::language_surface`) |
| `vox-shell-stdlib-types` | `vox_ast::shell_stdlib` |
| `vox-wasm-engine` | `vox_plugin_runtime_wasm::wasm_engine` |
| `vox-mesh-policy` | deleted; it duplicated `vox_scaling_policy::mesh_policy` |
| `vox-rename-registry` | test support in `vox-arch-check/tests/rename_registry/` |
| `vox-scientia-jsonschema-codegen` | kept, excluded from the workspace (standalone manifest) |

## Frozen set

Plugin crates (17): `vox-plugin-api`, `vox-plugin-browser`, `vox-plugin-catalog`,
`vox-plugin-host`, `vox-plugin-mens-candle-core`, `vox-plugin-mens-candle-cuda`,
`vox-plugin-mens-candle-metal`, `vox-plugin-nvml-probe`, `vox-plugin-populi-mesh`,
`vox-plugin-publication`, `vox-plugin-runtime-container`, `vox-plugin-runtime-wasm`,
`vox-plugin-sdk`, `vox-plugin-speech`, `vox-plugin-test-harness`, `vox-plugin-types`,
`vox-plugin-webhook`.

Core crates (107): every other `[crates]` row in `docs/src/architecture/layers.toml`.
That file is the list; this one does not repeat it so the two cannot drift.
