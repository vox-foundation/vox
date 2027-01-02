---
title: "Svelte 5/6 + TypeScript + Tauri 2 Full-Stack Codegen Research (2026)"
description: "Superseded historical research for Target::SvelteTs (removed in v14.0 Path A Lean); typed Tauri 2 IPC, Channel streaming, and capability-derived ACL generation remain active."
category: "Architecture SSOTs"
status: "deprecated"
domain: "gui"
topic: "web-frontend"
authorship: "llm-generated"
authorship_model: "gemini-4-carbon"
training_eligible: false
---

# Svelte 5/6 + TypeScript + Tauri 2 Full-Stack Codegen Research (2026)

<!-- kb:summary -->
This historical specification proposed adding dual frontend emission via Target::SvelteTs alongside React TSX, plus typed Tauri 2 full-stack Rust and TypeScript code generation. As of v14.0 (Path A Lean), the Target::SvelteTs frontend emitter and crates/vox-codegen-svelte crate are retired and deleted in favor of a single React 19 TypeScript target (--target=web) backed by the 3,033 B gzipped vox-signals.ts runtime, WASM compute modules, and TursoDB web topologies. The typed Tauri 2 IPC parameter structs, Channel streaming, generated TypeScript command clients, and capability-derived ACL manifests specified here remain active for desktop targets.
<!-- /kb:summary -->

> [!NOTE]
> **Superseded in `v14.0` (Path A Lean):** `Target::SvelteTs` and `crates/vox-codegen-svelte/` have been removed to eliminate dual-framework split-brain. See [`browser-deployment-beyond-dual-delegation-research-2026.md`](browser-deployment-beyond-dual-delegation-research-2026.md) and [`sovereign-browser-execution-roadmap-2026.md`](sovereign-browser-execution-roadmap-2026.md) for the live architecture. Typed Tauri 2 IPC, `Channel<T>` streaming, and least-privilege ACL generation remain active.

## Architectural Evolution from 2026-05 Baseline

Earlier comparative research (`docs/src/architecture/svelte-vs-react-frameworks-research-2026.md`) recommended keeping React TSX as the sole frontend emit target while mining Svelte syntax into `.vox`. That constraint was appropriate before `ADR 036` (`ProjectionBundle`) and `Target` exhaustiveness (`crates/vox-compiler/src/target.rs`) decoupled frontend emission cleanly behind `crates/vox-codegen/src/frontend_backend.rs`.

Today, **dual frontend emission (`Target::SvelteTs` + `Target::TypeScript`)** delivers major engineering and token-efficiency wins without duplicating language semantics or VUV validation:

1. **Zero Hook-Order / Stale-Closure Failure Modes:** Svelte 5/6 runes (`$state`, `$derived`, `$effect`, `$props`, `$bindable`) map 1:1 to Vox's `state`, `derived`, `effect`, `on mount`, and `.vox.ui` modules without React hook ordering rules or `useMemo`/`useEffect` dependency arrays.
2. **Smaller, Auditable Generated Output:** Emitted `.svelte` + `.svelte.ts` modules average **55–70% fewer tokens** than equivalent React TSX + context provider + `useCallback` wrappers, making interop inspection cheaper for agents and humans.
3. **Native Desktop Bundle Fit with Tauri 2:** SvelteKit configured with `@sveltejs/adapter-static` (`ssr = false`, `fallback = 'index.html'`) compiles to minimal static assets embedded directly in Tauri 2 (`src-tauri/`) with sub-50ms webview cold boot and zero React VDOM runtime overhead.
4. **Shared VUV v2 & Contract IR:** Both `Target::SvelteTs` and `Target::TypeScript` consume the identical `ProjectionBundle` (`WebIrModule` + `AppContractModule` + `RequiredRuntimeCapabilities`) and run the identical `EmissionProfile` VUV v2 validation gate before any file is emitted.

```vox-diagram
graph {
    direction: right
    node Vox: ".vox + .vox.ui Source"
    node Bundle: "ProjectionBundle (HIR -> WebIR + AppContract + Caps)"
    node Gate: "EmissionProfile VUV v2 Validate"
    node SvelteEmit: "Target::SvelteTs (Svelte 5 Runes + Snippets + .svelte.ts)"
    node ReactEmit: "Target::TypeScript (React TSX + Hooks)"
    node TauriEmit: "Target::RustTauri (Typed Commands + Channel + ACL)"
    node ClientEmit: "vox-api.ts / commands.ts (Contract IR)"
    Vox -> Bundle
    Bundle -> Gate
    Gate -> SvelteEmit
    Gate -> ReactEmit
    Gate -> TauriEmit
    Bundle -> ClientEmit
    SvelteEmit -> TauriEmit
}
```

---

## Target::SvelteTs Compiler & Emitter Design

### 1. Exhaustive Target & Feature Matrix Wiring

Per `crates/vox-compiler/src/target.rs` (which deliberately omits `#[non_exhaustive]` so adding a variant forces every downstream match arm to decide explicitly):

- Add `Target::SvelteTs` (`id() -> "svelte-ts"`) to `Target::ALL`.
- Update `crates/vox-compiler/src/feature_matrix.rs` (`Row` gains `svelte_ts: Support`) so every decorator, expression, statement, and declaration has an audited `Support` state across all 5 targets (`Interpreter`, `RustAxum`, `RustTauri`, `TypeScript`, `SvelteTs`).
- Update `crates/vox-codegen/src/emission_profile.rs` so `Target::SvelteTs` runs the full `validate_web_for_bundle(&bundle.web, registry)` VUV v2 gate.
- Route `crates/vox-codegen/src/frontend_backend.rs::emit_frontend` to a new `crates/vox-codegen-svelte/` crate (or `codegen_svelte` sibling module matching `vox-codegen-ts` layer bounds in `layers.toml`).

### 2. Construct-by-Construct Lowering (`Vox -> Svelte 5/6 + TypeScript`)

| Vox Construct | `Target::TypeScript` (React TSX) | `Target::SvelteTs` (Svelte 5/6 + TS) |
|---|---|---|
| `component Foo(a: str, b: int)` | `export function Foo({ a, b }: FooProps)` | `<script lang="ts"> let { a, b }: FooProps = $props(); </script>` |
| `state count: int = 0` | `const [count, set_count] = useState<number>(0);` | `let count = $state<number>(0);` |
| `derived doubled = count * 2` | `const doubled = useMemo(() => count * 2, [count]);` | `const doubled = $derived(count * 2);` |
| `effect: { log(count) }` | `useEffect(() => { log(count); }, [count]);` | `$effect(() => { log(count); });` |
| `on mount: { init() }` / `on cleanup` | `useEffect(() => { init(); return () => clean(); }, []);` | `$effect(() => { init(); return () => clean(); });` |
| `.vox.ui` module-scope state | React Context + Provider + `use<Name>()` | Exported reactive class / `$state` rune object in `<name>.svelte.ts` |
| `fragment Row(item: Item)` | Typed functional sub-component in `fragments.tsx` | Native `{#snippet row(item: Item)} ... {/snippet}` + `{@render row(x)}` |
| `bind=name` / `bind:value` | `value={name} onChange={(e) => set_name(...)}` | `bind:value={name}` (and `$bindable()` on component props) |
| `if cond { A } else { B }` | Ternary `{cond ? <A /> : <B />}` | `{#if cond}<A />{:else}<B />{/if}` |
| `for item in items key=item.id` | `{items.map((item) => <Item key={item.id} />)}` | `{#each items as item (item.id)}<Item />{/each}` |
| `style { ... }` | Scoped CSS import | Native single-file `<style>` block (automatically hashed by Svelte) |

### 3. SvelteKit Static Adapter & Vite Scaffold

Generated Svelte + Tauri projects (`vox init --target svelte-tauri` / `vox compile --target desktop --frontend svelte-ts`) emit a deterministic, `svelte-check`-clean scaffold:

- `svelte.config.js` / `package.json` pinned to `@sveltejs/kit`, `svelte@^5`, `@sveltejs/adapter-static` with `fallback: 'index.html'`, `strict: true`, and root `+layout.ts` setting `export const ssr = false; export const prerender = false;` so local WebView routing works offline in Tauri 2 without a Node server.
- `vite.config.ts` configured with `@tailwindcss/vite` (Tailwind v4) + `@sveltejs/kit/vite` and `clearScreen: false` for Tauri dev loop.
- **Verification Gate:** `vox compile` / CI runs `svelte-check --tsconfig ./tsconfig.json` and `vite build` on generated Svelte outputs, ensuring zero TypeScript or Svelte rune compiler errors.

---

## Best-of-All-Frameworks Primitives Stolen into Vox

To give Vox full-stack applications the ergonomics of SvelteKit 3, TanStack Start, and Next.js 16 *without* importing their runtime failure modes, Vox adopts five high-leverage patterns at the language and Contract IR layers:

### 1. TanStack Start: Schema-Validated URL Search Params (`url` + `routes`)

- **Problem Solved:** Manual `URLSearchParams` parsing drifts between links, filters, and backend queries, causing missing-param runtime bugs.
- **Vox Design:** Extend `routes { ... }` entries with an optional typed `search:` record (`page: int = 1`, `tab: TabKind = "overview"`, `q: str?`) validated at compile time. `link(to=routes.jobs.list(page=2, q="rust"))` and programmatic `navigate(...)` type-check every path and search param at compile time.
- **Lowering:** `Target::TypeScript` emits TanStack Router `validateSearch` / typed Zod search schemas; `Target::SvelteTs` emits a reactive URL-synced `$state` rune store backed by SvelteKit's `goto` + schema parser.

### 2. TanStack Start: Pre-Render `loader` to Component Prop Type-Flow

- **Problem Solved:** LLMs frequently write components assuming fetched data is non-null before async loading completes, or mismatch loader return shapes and component props.
- **Vox Design:** A `routes` entry binding `loader=fetch_jobs` to `component=JobsPage` statically verifies that `JobsPage`'s `data` prop type matches `fetch_jobs`'s unwrapped `Ok` return type, while automatically wiring `pending` and `error` boundary slots.

### 3. SvelteKit 3 Remote Functions + TanStack Query: `@live` Streams & Declarative `invalidates`

- **Vox Design:**
  - `@endpoint(kind: query, live: true)` or `@live query watch_runs(...) to Stream[RunEvent]` lowers to WebSockets/SSE on `Target::RustAxum` and **`tauri::ipc::Channel<T>`** on `Target::RustTauri`.
  - `@endpoint(kind: mutation, invalidates: [list_runs, get_summary])` automatically emits reactive query invalidation (and optional typed optimistic reducer hooks) in both `vox-tanstack-query.tsx` and the Svelte 5 query store (`vox-svelte-query.svelte.ts`).

### 4. Next.js 16 Cache Components Without the Footguns: Pure `@cache(ttl, tags)`

- **Problem Solved:** Next.js 16's `'use cache'` directive fails unpredictably at runtime when developers accidentally read `cookies()`, `headers()`, or session context inside a cached scope.
- **Vox Design:** Add `@cache(ttl: "5m", tags: ["catalog"])` on `@endpoint(kind: query)` / `fn` declarations alongside `invalidate_tag("catalog")`. Because Vox already tracks effects (`@uses(...)` / `effect_check.rs`), the compiler **forbids `@cache` functions from declaring `auth`, `session`, `headers`, or `env` user-context reads** unless explicitly keyed via `@cache(vary: [user_id])`. The bug becomes unrepresentable at compile time.

### 5. Svelte 5 Snippets & Universal `.vox.ui` Stores

- Already partially landed in `fragment_emit.rs` and `reactive_module_emit.rs` (`ADR 032`, `ADR 033`). Under `Target::SvelteTs`, `fragment` lowers directly to native `{#snippet}` blocks (zero wrapper component overhead), and `.vox.ui` lowers directly to `.svelte.ts` modules with `$state` class fields and methods.

---

## Turnkey Tauri 2 Full-Stack Codegen Upgrades

Inspection of `crates/vox-codegen/src/codegen_rust/emit/mod.rs:466-515` reveals why current Tauri 2 generation is still fragile for complex full-stack apps:

1. **Untyped JSON Indexing Today:** `emit_tauri_command` generates `async fn foo(request: serde_json::Value) -> Result<..., String>` and indexes `request["param"].clone()`. Misspelled keys, wrong enum variants, or invalid JSON errors only fail at runtime inside the WebView.
2. **Typed Structs & Structured Errors (`TAURI2-01`):** Upgrade `emit_tauri_command` to emit typed Rust `#[derive(serde::Deserialize)]` argument structs (or typed positional args matching `AppContract`), structured `#[derive(serde::Serialize)]` `VoxTauriError { code, message, field }` ADTs, and native `tauri::State<'_, AppState>` injection.
3. **Real-Time Streaming via `tauri::ipc::Channel<T>` (`TAURI2-02`):** Lower `@live` queries and `StreamSub` channels (`contracts/channels.v1.yaml`) to `on_event: tauri::ipc::Channel<Payload>` arguments, eliminating polling loops (`5000ms` polling bugs fixed in VoxAxis `v7.6`).
4. **Generated End-to-End Typed `commands.ts` (`TAURI2-03`):** From `ContractIr` / `AppContractModule`, emit `commands.ts` (`specta`-grade typed async wrappers + `Channel` subscription helpers) imported by `vox-api.ts` so calling a Tauri command from Svelte 5 or React has zero string command names and 100% compile-time argument/return checking.
5. **Capability-Driven `capabilities/default.json` (`TAURI2-04`):** Currently `emit_tauri_default_capability_json` only checks `needs_stt` (`mod.rs:681`). Wire `RequiredRuntimeCapabilities` (`bundle.capabilities`) through `vox-tauri-codegen`'s `tauri_permission_allow_list` into `src-tauri/capabilities/default.json` and `src-tauri/Cargo.toml` plugin dependencies (`fs`, `dialog`, `notification`, `http`, `shell`, `vox-tauri-stt`), following least-privilege Tauri v2 ACLs.

---

## Bidirectional Polyglot Interop (`.svelte`, `.tsx`, `.ts`, `.mjs`)

- **Vox Importing External Components (Planned v11.0 Syntax):** Generalize `extern fn` to `extern component`:
  ```text
  // Proposed v11.0 syntax (roadmap — not yet compiled by shipped voxc)
  extern component TerminalWell(session_id: str, on_data: fn(str)) = "./TerminalSessionPane.svelte"
  ```
  Type-checked against a compiler-extracted `.vox.types.json` / `.d.ts` prop signature (`vox import-types`) so prop typos or missing callbacks fail `vox check`.
- **External Svelte / React / `.mjs` Consuming Vox:** Emitted Svelte/React components and `vox-api.ts` ship a single clean barrel (`vox-api.ts` + `commands.ts` + `types.ts` + `schemas.ts`) usable directly from any Vite/SvelteKit/Next.js/Tauri 2 workspace or Node `.mjs` automation script.

---

## Verification Matrix

1. **Compiler & Matrix Tests:** `Target::ALL` exhaustive check, `feature_matrix` parity tests, `EmissionProfile` VUV v2 tests for `Target::SvelteTs`.
2. **Svelte Compilation Oracle:** Integration tests in `vox-codegen-svelte` / `vox-cli-tests` running real `svelte-check` and `vite build` over emitted `.svelte` / `.svelte.ts` / `commands.ts` outputs (fail-closed, zero `any` escape hatches).
3. **Tauri 2 Full-Stack E2E:** Generated standalone Svelte 5 + Tauri 2 full-stack workbench compiling `src-tauri` via `cargo check` / `cargo test` (testing typed commands, `Channel<T>` stream delivery, and `capabilities/default.json` permissions) plus Playwright WebView verification.
