# Phase 602 Context — First-Class `Target::SvelteTs` (`SVELTE-01..05`)

**Workstream:** `vuv-svelte-tauri-flywheel-v110`
**Requirements:** `SVELTE-01`, `SVELTE-02`, `SVELTE-03`, `SVELTE-04`, `SVELTE-05`
**Locked Decisions Applied:**
- **A1:** Auto-accept SSOT-aligned architecture decisions.
- **A2:** Add peer crate `crates/vox-codegen-svelte/` embedded via `#[path = "../../vox-codegen-svelte/src/mod.rs"]` in `crates/vox-codegen/src/lib.rs` (zero normal workspace dependencies -> zero new `crate-edges` entries, zero `vox-compiler` fan-in bump, zero third-party `Cargo.lock` dependencies). Registered in `Cargo.toml`, `docs/src/architecture/layers.toml`, `docs/src/architecture/where-things-live.md`, and `contracts/capabilities/domains.v1.yaml`.
- **A3:** Never mutate git state (`git add`/`commit`/etc.) or `.planning/active-workstream` due to concurrent `v10.5` edits in `crates/vox-gui/ui/`.

## Architectural Design
1. `Target::SvelteTs` (`"svelte-ts"`) participates exhaustively in `target.rs`, `feature_matrix.rs`, `emission_profile.rs` (running full VUV v2 WebIR validation identically to `Target::TypeScript`), `frontend_backend.rs`, `canonical_ladder.rs`, and `vox-cli/src/commands/compile.rs`.
2. `crates/vox-codegen-svelte/` reads exclusively from `crate::projection_bundle::project_bundle_from_hir(hir)` and `crate::web_ir::*` + `crate::codegen_ts::vox_client`.
3. Emitted Svelte 5 files strictly use `$props()`, `$state()`, `$derived()`, `$effect()`, `$bindable()`, `{#snippet}` / `{@render}`, `bind:value` / `bind:checked`, `{#if}`, `{#each ... (key)}`, `{#await}`, native Svelte 5 `on*={...}` attributes, `.svelte.ts` universal reactive stores, and SvelteKit static SPA scaffold (`ssr = false`). Zero Svelte 4 syntax is permitted (`audit_no_svelte4_syntax` guard).
