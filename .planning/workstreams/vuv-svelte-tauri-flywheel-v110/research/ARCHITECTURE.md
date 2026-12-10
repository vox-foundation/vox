# Architecture Research: Milestone `v11.0` (`vuv-svelte-tauri-flywheel-v110`)

**Researched:** 2026-12-06

## 1. Compiler & Projection Topology

`ProjectionBundle` (`crates/vox-codegen/src/projection_bundle.rs`) remains the single HIR lowering seam (`ADR 036`). Adding VUV v2 and `Target::SvelteTs` plugs into existing seams with zero IR split-brain:

- **VUV v2 Validators (`crates/vox-codegen/src/web_ir/`):** Run identically inside `EmissionProfile::validate_bundle_with_registry` for `Target::TypeScript`, `Target::SvelteTs`, and mobile (`vox-rn-codegen`).
- **Frontend Target Dispatch (`crates/vox-codegen/src/frontend_backend.rs`):** Routes `Target::TypeScript` -> `vox-codegen-ts` and `Target::SvelteTs` -> `vox-codegen-svelte`. Both share `ContractIr` (`vox-compiler::contract_ir`) for `vox-api.ts` and `commands.ts`.
- **Tauri 2 Shell (`crates/vox-codegen/src/codegen_rust/emit/mod.rs` & `vox-tauri-codegen`):** Emits typed `#[tauri::command]` parameter structs, `Channel<T>` bindings, and `src-tauri/capabilities/default.json` derived from `bundle.capabilities` (`@uses`).

## 2. In-Chat CV Flywheel Integration (`agent_loop.rs` -> `Loquela`)

```vox-diagram
graph {
    direction: right
    node Knobs: "Loquela (clutch, cv_mode, cv_max_passes)"
    node Hook: "agent_loop PostToolBatch / Stop"
    node Stage0: "Stage 0: VUV v2 Compile"
    node Stage1: "Stage 1: Headless audits.ts + RGBA"
    node Stage2: "Stage 2: visus_review (sha256 Cache)"
    node Route: "oMLX VLM / Haiku -> Sonnet / Opus"
    node Ui: "ChatCvFlywheelReceipt + TRACE-04 DPO"
    Knobs -> Hook
    Hook -> Stage0
    Stage0 -> Stage1
    Stage1 -> Stage2
    Stage2 -> Route
    Route -> Ui
}
```

## 3. `oMLX` & Spoke Governance Boundary

- **Serving:** `ProviderType::OmlxLocal` connects `vox-llm-egress` and `vox-orchestrator::models` to `http://127.0.0.1:8000/v1` with `provider_uses_prefix_kv_cache = true` and Candle->MLX adapter export.
- **Policy:** `contracts/mens/spoke-scope-policy.v1.yaml` + `vox ci spoke-policy-guard` enforce the 4 canonical spokes (`vox-lang`, `harness`, `vox-arch`, `oratio`), 1 gated bake-off (`ui-interop`), and 8 forbidden deterministic spokes.

## 4. VoxAxis Self-Hosting (`vox-gui`)

- `contracts/frontend/surface-ownership.v1.yaml` introduces `vox-vuv-hybrid` so `crates/vox-gui/vox_src/` `.vox` modules emit typed `.tsx` surfaces into `crates/vox-gui/ui/src/generated/surfaces/` wave by wave, bridging `RomanSurfaceHeader`, `RomanBrassGauge`, `xterm.js`, and Canvas2D stages via `extern component`.
