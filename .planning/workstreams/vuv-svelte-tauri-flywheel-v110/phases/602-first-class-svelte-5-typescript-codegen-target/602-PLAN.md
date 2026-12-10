# Phase 602 Plan — First-Class `Target::SvelteTs` (`SVELTE-01..05`)

1. **Compiler & Matrix Spine (`SVELTE-01`):**
   - Sync `@live` / `@cache` in `crates/vox-language-surface/src/lib.rs` and `feature_matrix.rs`.
   - Add `Target::SvelteTs` (`"svelte-ts"`) in `target.rs` and `svelte_ts: Support` across `feature_matrix.rs` rows.
   - Update exhaustive `Target` matches in `emission_profile.rs`, `frontend_backend.rs`, `canonical_ladder.rs`, and `compile.rs`.
2. **Zero-Edge Peer Crate `crates/vox-codegen-svelte/` (`SVELTE-01..04`):**
   - Register in `Cargo.toml`, `docs/src/architecture/layers.toml`, `docs/src/architecture/where-things-live.md`, and `contracts/capabilities/domains.v1.yaml`.
   - Implement standalone `src/lib.rs` (rune/Svelte4 lint guard + scaffold types) and `vox-codegen`-embedded `src/{mod.rs,component.rs,stores.rs,routes.rs,scaffold.rs}` emitting Svelte 5 `.svelte`, `.svelte.ts` stores/state machines, and SvelteKit static adapter SPA files.
3. **RED -> GREEN Verification (`SVELTE-05`):**
   - Create `crates/vox-codegen-svelte/tests/svelte5_codegen_test.rs` testing Svelte 5 runes, zero Svelte 4 syntax, VUV v2 `examples/forbidden/vuv2_*.vox` parity, `.vox.ui` & `state_machine` `.svelte.ts` lowering, SvelteKit static scaffold, and real `tsc --noEmit` + `vite build` (plus `svelte-check` when installed) execution over generated output.
   - Verify `language_surface_ssot_test`, `vox-compiler`, `vox-codegen`, `vox-codegen-svelte`, `vox-cli-ci crate_edges`, and `vox-arch-check`.
