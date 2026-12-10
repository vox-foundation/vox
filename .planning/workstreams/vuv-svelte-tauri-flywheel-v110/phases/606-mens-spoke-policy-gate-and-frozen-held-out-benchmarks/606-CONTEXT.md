# Phase 606 Context: MENS Spoke Policy Gate & Frozen Held-Out Benchmarks

- **Workstream:** `vuv-svelte-tauri-flywheel-v110` (`v11.0`)
- **Requirements:** `SPOKE-01`, `SPOKE-02`
- **Dependencies:** Phases 600, 601, 602, 603 (all sealed complete)
- **GPU Discipline:** 100% CPU (`0` Metal GPU jobs)

## Locked Decisions & Scope

1. **`SPOKE-01` (`vox ci spoke-policy-guard`):**
   - Authoritative contract: `contracts/mens/spoke-scope-policy.v1.yaml` validated against `contracts/mens/spoke-scope-policy.v1.schema.json`.
   - Enforces the canonical 4 active spokes (`vox-lang`, `harness`, `vox-arch`, `oratio`), 1 experimental-gated bake-off spoke (`ui-interop`), and 8 forbidden compiler/codegen/deterministic-owned spokes (`css`, `tailwind`, `sql`, `openapi`, `dockerfile`, `tauri-json`, `mermaid`, `visus-vlm`).
   - Validates:
     - Contract self-consistency (all 8 forbidden spokes present, non-empty existing `owned_by_compiler_or_codegen` paths, no `eval_suite`/`gate_p_value_max` on forbidden spokes; `eval_suite` + `gate_p_value_max <= 0.05` on active/experimental spokes).
     - `mens/config/domain-profiles.yaml` (active `base:` profiles resolve to allowed spokes; no profile targets a forbidden spoke).
     - `contracts/mens/training-presets.v1.yaml` (no preset targets a forbidden spoke).
     - `mens/config/mix-*.yaml` (no mix config targets a forbidden spoke).
     - `mens/config/hub-cards.yaml` (no active/trained/gated spoke entry targets a forbidden spoke).
     - `vox-corpus` spoke extractors (`SpokeKind` / `OrganicSpokeKind` / named extractors match allowed scope).
   - Registered as `vox ci spoke-policy-guard` in `crates/vox-cli-ci/src/cmd_enums.rs`, `contracts/operations/catalog.v1.yaml`, `contracts/policy/policy-registry.v1.yaml`, `contracts/ci/check-targets.v1.yaml`, and `pre_push.rs`.

2. **`SPOKE-02` (Three Frozen Held-Out Benchmark Suites):**
   - Constructed and oracle-verified **before** any `v11.0` corpus extraction or training begins (`A2`/`SPOKE-02`).
   - `mens/data/vuv_v2_bench/items.v1.jsonl` (`64` items, `training_eligible: false`): VUV v2 30 primitives, typed kwargs, `@island`, `@live`, `@cache`, typed search params, `form action`, accessibility/touch-target/theme contrast, mobile safe-area layout, and forbidden pattern repairs. Every `reference` compiles through `vox_compiler`.
   - `mens/data/vox_arch_rust_bench/items.v1.jsonl` (`64` items, `training_eligible: false`): `vox-crypto` facades, Clavis `vox_secrets::resolve_secret`, `vox-db` store ops, `vox_actor_runtime::llm`, `layers.toml` DAG discipline, Tauri 2 `#[tauri::command]` + `Channel<T>`, and Candle-Metal buffer alignment. Every `reference` + `hidden_tests` parses cleanly via `syn::parse_file`.
   - `mens/data/polyglot_ui_interop_bench/items.v1.jsonl` (`64` items, `training_eligible: false`): Svelte 5 runes (`$state`, `$derived`, `$props`, `Snippet`) vs forbidden Svelte 4 syntax, Tauri v2 `@tauri-apps/api/core` `invoke`/`Channel`/ACL vs v1, Tailwind v4 `@theme`, `.mjs` ESM guards, and TSX/Svelte -> `.vox` VUV v2 translation.
   - All 3 registered in `HeldoutFirewall` (`REL_SPOKE_HELDOUT_SUITES`, `10` spoke suites + `6` v9.6 suites = `16` total) and frozen in `contracts/eval/heldout-digests.v1.json` via `xxh3_128`.
