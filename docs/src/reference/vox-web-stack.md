---
title: "Vox full-stack web UI — single source of truth"
description: "Canonical reference for Vox full-stack UI compilation: VUV v2 30-primitive WebIR validation, unified React 19 + Fine-Grained Signals (--target=web), TanStack, and Tauri 2 targets, extern component bridges, and vox-vuv-hybrid self-hosting."
category: "Language Reference"
training_eligible: true

schema_type: "TechArticle"
code_anchors:
  - "crates/vox-cli/src/lib.rs"
  - "crates/vox-gui/src/main.rs"
  - "contracts/frontend/surface-ownership.v1.yaml"
  - "crates/vox-gui/src/main.rs"
  - "crates/vox-gui/ui/src/App.tsx"
---

# Vox full-stack web UI — single source of truth

> [!NOTE]
> **Path C (implemented):** reactive UI uses `component Name(...) { state ... view: ... }`. The `@island` decorator was retired 2026-05-03 — see [architecture/external-frontend-interop-plan-2026](../architecture/external-frontend-interop-plan-2026.md). For component declaration syntax and inner JSX rules, see the [Web Model Reference](ref-web-model.md). Suppress legacy-hook warnings in fixtures with **`VOX_SUPPRESS_LEGACY_HOOK_LINTS=1`** ([`env-vars.md`](env-vars.md)).

## Language boundary

- **`.vox` source** uses **only Vox syntax** (including Vox JSX-like UI). Do not embed TypeScript or JavaScript in `.vox` files.
- **TypeScript and React** appear only in **generated artifacts** (`dist/`, `app/src/generated/`) and **pnpm scaffolds** under `crates/vox-cli` templates. External React frontends import these generated components or call the generated `vox-client.ts` directly — see [architecture/external-frontend-interop-plan-2026](../architecture/external-frontend-interop-plan-2026.md).

## Shipped stack

| Layer | Role |
| ----- | ---- |
| `vox-compiler` / `vox-codegen` (`web_ir`) | VUV v2 30-primitive lowering + compile-time WCAG 4-theme contrast, box-layout overflow, touch-target, totality, and typography gates |
| `vox-codegen-ts` (`Target::TypeScript` / `--target=web`) | Unified frontend target (`v14.0-lean` Path A): `component`, `routes {`, `extern component`, tables → React 19 `.tsx` / `.ts`, `vox-signals.ts` (`useSyncExternalStore` + `voxBatch`, `3,033 B` gzipped), and `commands.ts` / `vox-api.ts` |
| `vox-codegen/src/wasm_compute/` & `turso_web/` | Optional `@place(compute)` WASM compute (`0` files when absent) and 3-topology browser TursoDB (`local-first`, `client-server`, `ephemeral`); legacy Svelte emitter retired in `v14.0-lean` |
| `vox-codegen` (`tauri_codegen.rs`) | Axum HTTP handlers + Turnkey Tauri 2 typed `#[tauri::command]`, `Channel<T>` `@live` streams, and least-privilege `capabilities/default.json` |
| `vox-rn-codegen` | Mobile React Native + Expo lowering (`safe_area`, `@back_button`, `@deep_link`, `@push`) sharing VUV v2 validation |
| `vox import-ui` / `vox import-types` | Structural TSX/Svelte 5/HTML → `.vox` VUV v2 lifter and zero-`any` `.d.ts`/`.tsx`/`.svelte` `extern component` type importer |

## Canonical Frontend

> [!IMPORTANT]
> **`crates/vox-gui` is the canonical primary Vox user-facing GUI and orchestration surface** (see [ADR 045](../adr/045-tauri-gui-replaces-axum-dashboard.md), ratified). The legacy Axum `vox-dashboard` this section previously described was decommissioned 2026-05-12 and no longer exists in the tree.
> `apps/editor/vox-vscode/` is **deprecated** and retained only for its LSP client. Ship new MCP behavior, capability UX, and visualization in `crates/vox-gui/` — not in the VS Code extension.

The **Tauri 2 desktop GUI** (`crates/vox-gui/`) is the primary Vox user surface. It ships as a native application shell and communicates with the orchestrator via Tauri IPC (`invoke()`/events) — not a served web page or WebSocket. Its command surface is generated from `vox-cli`'s `clap` manifest (`CommandCatalog`), so any command added to `vox-cli` appears automatically in the GUI; see [ADR 045](../adr/045-tauri-gui-replaces-axum-dashboard.md).

Frontend lifecycle ownership (canonical vs experimental vs fixture-only) is tracked in [`frontend-surface-ownership.md`](frontend-surface-ownership.md) and the machine-readable contract [`contracts/frontend/surface-ownership.v1.yaml`](../../../contracts/frontend/surface-ownership.v1.yaml).

- **Entry point:** `crates/vox-gui/src/main.rs` (Rust/Tauri) + `crates/vox-gui/ui/src/App.tsx` (React)
- **Backend:** `crates/vox-gui/src/commands/` — Tauri IPC command handlers
- **Unified Grammar**: Vocabulary is synchronized via **`tree-sitter-vox/GRAMMAR_SSOT.md`**.
- **Retired**: Legacy `frontend/` (Next.js), `packages/vox-ui/`, the Axum `vox-dashboard`, and VS Code as primary surface have all been removed/deprecated.

## UI authoring track: `vox-gui` uses `vox-vuv-hybrid` in-place `.vox` self-hosting

`crates/vox-gui` runs on **`authoring_track: vox-vuv-hybrid`** as declared in [`contracts/frontend/surface-ownership.v1.yaml`](../../../contracts/frontend/surface-ownership.v1.yaml) (see [`vox-axis-self-hosting-dogfood-roadmap-2026.md`](../architecture/vox-axis-self-hosting-dogfood-roadmap-2026.md)):

- Canonical `.vox` VUV v2 studio headers, brass telemetry gauges, and terminal wells live under `crates/vox-gui/vox_src/*.vox` (`PoliciesView.vox`, `ApprovalsView.vox`, `ModelsView.vox`, `SkillsPluginsView.vox`, `CommandCatalogForm.vox`, `HarnessHealthView.vox`, `GsdStudioView.vox`), bridging existing React chrome (`RomanSurfaceHeader`, `RomanBrassGauge`, `CommandWorkspaceNav`) through zero-`any` typed `extern component` declarations.
- `vox ci gui-vuv-sync --check` (`crates/vox-codegen/src/gui_vuv_sync.rs`) compiles every `.vox` surface with zero warnings, runs VUV v2 WebIR validation, verifies byte-for-byte parity against `crates/vox-gui/ui/src/generated/vuv/*VuvDeck.tsx`, and confirms live JSX consumption inside the host views.
- Imperative WebGL2/Canvas2D engines (`xterm.js`, `worldRenderer.ts`, `riverCanvasRenderer.ts`) remain TypeScript modules composed via typed `extern component` boundaries.

## Not part of Vox

Vox does **not** ship HTML-fragment UIs or classless CSS microframeworks as first-class product paths. Use **React + Vite + Tailwind/ShadCN + TanStack Router** (→ TanStack Start per [ADR 010](../adr/010-tanstack-web-spine.md)) for all interactive web UI.

## Typed web API client and HTTP verbs

- **`vox-client.ts`** is emitted when the module has any `query`, `mutation`, or `server` declarations.
- **`query`** uses **`GET`** against `/api/query/<name>` with **deterministic JSON-in-query** encoding (sorted keys; each argument value is JSON-serialized then URL-encoded). This matches the generated Axum handlers.
- **`mutation`** and **`server`** use **`POST`** with a JSON body — same shapes as Axum.

Normative detail: [vox-codegen.md](../reference/cli.md) (transport section) and [vox-fullstack-artifacts.md](vox-fullstack-artifacts.md).

## TanStack Start vs manifest-driven SPA

- **Vite SPA scaffold (default):** when `routes.manifest.ts` is present, the scaffold writes **`vox-manifest-router.tsx`** + **`vox-manifest-route-adapter.tsx`** and drives the router from **`voxRoutes`** ([`spa.rs`](../../../crates/vox-cli/src/templates/spa.rs), [`frontend.rs`](../../../crates/vox-cli/src/frontend.rs)).
- **TanStack Start (opt-in):** the scaffold still seeds **file-based** `src/routes/*` and **`routeTree.gen.ts`**. If the compiler emitted **`routes.manifest.ts`**, the scaffold also adds **`vox-manifest-route-adapter.tsx`** as a **shared helper** you can merge into a programmatic router — it does **not** replace the default file-route `router.tsx` automatically.

## Mobile browser baseline

For mobile support, this web stack is the primary delivery surface for Vox applications.

- Generated app shells must emit a viewport meta tag and mobile-safe root layout defaults.
- Templates should keep touch ergonomics sane by default (tap-target sizing and responsive spacing in base CSS).
- Mobile support here means browser compatibility for generated Vox apps, not running the full Vox CLI/runtime on-device.
- Keep framework/runtime internals behind WebIR/AppContract/RuntimeProjection boundaries when extending mobile behavior.

## External references (ecosystem)

- [TanStack Router + Vite](https://tanstack.com/router/latest/docs/installation/with-vite)
- [TanStack Start (React)](https://tanstack.com/start/latest/docs/framework/react/overview)

## Implementation touchpoints

- Templates: `crates/vox-cli/src/templates/` (`spa.rs`, `tanstack.rs`; `package.json`, Vite config).
- Frontend build: `crates/vox-cli/src/frontend.rs`.
- v0: `crates/vox-cli/src/v0.rs`, `crates/vox-cli/src/v0_tsx_normalize.rs`.
- React hook mapping / `component` emission: `crates/vox-codegen-ts/src/component.rs` (imports [`react_bridge`](../../../crates/vox-compiler/src/react_bridge.rs): Vox `use_*` → React hooks, shared AST walks). Path C reactive: `crates/vox-codegen-ts/src/reactive/mod.rs`, `crates/vox-codegen-ts/src/hir_emit/mod.rs`. Server-fn API path prefix: [`web_prefixes::SERVER_FN_API_PREFIX`](../../../crates/vox-compiler/src/web_prefixes.rs) (HIR + TS fetch URLs stay aligned). Route manifest + typed client: [`codegen_ts/route_manifest.rs`](../../../crates/vox-codegen-ts/src/route_manifest.rs), [`codegen_ts/vox_client.rs`](../../../crates/vox-codegen-ts/src/vox_client.rs); Start file layout glue lives in [`codegen_ts/scaffold.rs`](../../../crates/vox-codegen-ts/src/scaffold.rs) and CLI templates (`tanstack.rs`). Opt-out for legacy-hook warnings: env **`VOX_SUPPRESS_LEGACY_HOOK_LINTS`** ([`env-vars.md`](env-vars.md)).
- **`vox run` auto mode**: `crates/vox-cli/src/commands/run.rs` + `commands/runtime/run/run.rs` — default is an `@page` scan in the first 8 KiB; override with **`[web] run_mode`** in `Vox.toml` (`auto` \| `app` \| `script`) or env **`VOX_WEB_RUN_MODE`** (same values; parsed in `vox-config`).
- **TanStack Start scaffold (opt-in)**: `Vox.toml` **`[web] tanstack_start = true`** or **`VOX_WEB_TANSTACK_START=1`** — `crates/vox-cli/src/templates/mod.rs` + `frontend.rs` emit Start file layout + `@tanstack/react-start` (see [vox-fullstack-artifacts.md](vox-fullstack-artifacts.md)).
- **External frontend interop (2026)**: `component` declarations lower to plain TSX under the generated `app/` directory; an external React/TanStack/mobile app imports them or calls the endpoints declared in `.vox` via the generated `vox-client.ts`. SSG HTML shells still come from `crates/vox-cli/src/utils/ssg/mod.rs` + `routes {`. Full plan: [architecture/external-frontend-interop-plan-2026](../architecture/external-frontend-interop-plan-2026.md).

**Web IR gate matrix (OP-S068, OP-S129, OP-S152, OP-S209):** parity and validate thresholds are enumerated under [acceptance gates G1–G6](../archive/research-2026-q1/internal-web-ir-implementation-blueprint.md) with tests in `web_ir_lower_emit.rs`, `reactive_smoke.rs`, `pipeline.rs`, and `full_stack_minimal_build.rs`.

## Data grids (TanStack Table)

For **dense, interactive tables** (sorting, filtering, column visibility, virtualization), **[@tanstack/react-table](https://tanstack.com/table/latest)** is the usual fit: headless hooks compose with your design system (e.g. ShadCN data-table patterns). **Hand-rolled** `<table>` markup or simple mapped lists stay appropriate when you do not need those features—avoid pulling Table only for static layouts.

## Roadmap

- [TanStack web roadmap](../archive/research-2026-q1/tanstack-web-roadmap.md) — phases Router → Start, SSR, workspace merge.
- [TanStack web backlog](../archive/research-2026-q1/tanstack-web-backlog.md) — checkbox task decomposition.
- [ADR 010 — TanStack web spine](../adr/010-tanstack-web-spine.md) — decisions (topology, examples, v0, `vox-codegen-html` retirement).
- [ADR 012 — Internal web IR strategy](../adr/012-internal-web-ir-strategy.md) — ranked trade-offs and migration plan for compiler-owned frontend IR while keeping React ecosystem interop.
- [Internal Web IR implementation blueprint](../archive/research-2026-q1/internal-web-ir-implementation-blueprint.md) — weighted execution plan and staged task quotas for compiler migration.
- [WebIR operations catalog (OP-0001..OP-0320)](../archive/research-2026-q1/internal-web-ir-implementation-blueprint.md) — ordered, file-by-file operation map with complexity/test/token budgets.
- [Internal Web IR side-by-side schema](../archive/research-2026-q1/internal-web-ir-implementation-blueprint.md) — parser-grounded current-vs-target full-stack representation mapping.
- [WebIR K-complexity quantification](../archive/research-2026-q1/internal-web-ir-implementation-blueprint.md) — token+grammar+escape-hatch delta for the canonical worked app.
- [WebIR K-metric appendix](../archive/research-2026-q1/internal-web-ir-implementation-blueprint.md) — reproducible class registries, worked counts, and equation trace.

## Examples (canonical `.vox` shape)

- [`examples/STYLE.md`](../../../examples/STYLE.md) — target formatting for golden examples (LLM + human).
- [`examples/PARSE_STATUS.md`](../../../examples/PARSE_STATUS.md) — golden vs optional strict parse (`VOX_EXAMPLES_STRICT_PARSE`).

## Related docs

- [vox-codegen.md](../reference/cli.md) — `routes.manifest.ts`, `vox-client.ts` transport (**GET** `query` / **POST** `mutation` and `server`).
- [vox-fullstack-artifacts.md](vox-fullstack-artifacts.md) — build outputs, Express `server.ts` opt-in, containers.
- [`cli.md`](cli.md) — CLI including `vox populi` (feature `populi`).
- [TanStack SSR with Axum](../how-to/tanstack-ssr-with-axum.md) — dev topology during SSR adoption.
- [Mens SSOT](populi.md) — worker/runtime mens registry and HTTP control plane; not emitted by `vox-codegen-*` (operator env only).
- [`AGENTS.md`](../../../AGENTS.md) — architecture index.

