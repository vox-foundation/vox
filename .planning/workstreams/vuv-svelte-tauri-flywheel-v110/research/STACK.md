# Stack Research: Milestone `v11.0` (`vuv-svelte-tauri-flywheel-v110`)

**Researched:** 2026-12-06
**Scope:** Svelte 5/6 + SvelteKit static adapter + Tailwind v4 + Tauri 2 typed IPC + React Native mobile parity + Apple Silicon `oMLX` + existing Vox VUV / CV Flywheel stack.

## 1. Frontend Stack (`Target::SvelteTs` & `Target::TypeScript`)

- **Svelte 5 / Svelte 6 Runes:** `$state`, `$derived`, `$effect`, `$props`, `$bindable`, `{#snippet}`, and `.svelte.ts` universal reactive classes map 1:1 to Vox's `state`, `derived`, `effect`, `on mount`, `fragment`, `bind=`, and `.vox.ui` modules (`ADR 032`, `ADR 033`).
- **SvelteKit Static Adapter (`@sveltejs/adapter-static`):** Configured with `pages: 'build'`, `assets: 'build'`, `fallback: 'index.html'`, `strict: true`, and root `+layout.ts` `export const ssr = false; export const prerender = false;` so client-side routing and Tauri 2 WebView initialization run 100% offline with zero Node server.
- **Headless Accessible Primitives & Styling:**
  - `Target::SvelteTs`: **Bits-UI** + **Tailwind CSS v4** (`@tailwindcss/vite`, `@theme` tokens, `data-slot`) + **Paneforge** (`split_pane`) + **lucide-svelte** (`icon`).
  - `Target::TypeScript`: Existing unified **`radix-ui@^1.8.1`** + Tailwind v4 `data-slot` + `react-resizable-panels` + `lucide-react` (`crates/vox-gui/ui`).
  - **Mobile (`vox-rn-codegen`):** React Native + Expo + `vox-runtime-rn` uniffi bridge (`@back_button`, `@deep_link`, `@push`, `safe_area`).
- **Compile Oracle:** `svelte-check --tsconfig ./tsconfig.json` + `tsc --noEmit` + `vite build`.

## 2. Backend & Desktop Shell Stack (`Target::RustTauri`)

- **Tauri 2 Typed Commands & Streaming:** Replace `request: serde_json::Value` indexing in `crates/vox-codegen/src/codegen_rust/emit/mod.rs` with typed `#[derive(Deserialize)]` command structs, `Result<T, VoxCommandError>`, and **`tauri::ipc::Channel<T>`** for `@live` reactive server streams.
- **Type-Safe Client Bindings (`commands.ts` + `vox-api.ts`):** Emit `tauri-specta`-equivalent typed TypeScript wrappers directly from `ContractIr` / `AppContractModule` (zero external proc-macro dependency bloat) and fold `types.ts`, `schemas.ts`, `urls.ts`, `commands.ts`, and `vox-client.ts` into a single `vox-api.ts` barrel.
- **Capability Projection (`vox-tauri-codegen`):** Project `@uses(...)` `RequiredRuntimeCapabilities` via `contracts/capability/runtime-capabilities.v1.yaml` straight into `src-tauri/capabilities/default.json` and `src-tauri/Cargo.toml` plugins.

## 3. Local Inference & Training Stack (`oMLX` + Candle-Metal)

- **Candle QLoRA Training (`vox-plugin-mens-candle-metal`, `vox-plugin-mens-candle-core`):** Retains `W-BFD` sequence packing, `forward_packed` block-diagonal causal masking, `--use-rslora`, and `HeldoutFirewall`.
- **Apple Silicon `oMLX` Serving (`ProviderType::OmlxLocal`):**
  - OpenAI (`/v1/chat/completions`, `/v1/embeddings`, `/v1/rerank`) and Anthropic (`/v1/messages`) compatible local HTTP server (`127.0.0.1:8000`).
  - RAM + Safetensors-SSD **tiered paged KV cache** preserving system + tool prefixes across turns and server restarts (`<5s` repeat TTFT).
  - **`EnginePool` multi-LoRA serving** + **VLM** (`TaskCategory::Visus`) on Apple Silicon Unified Memory.
  - Deterministic Candle QLoRA -> MLX LoRA (`adapter_config.json` + `adapters.safetensors`) export in `vox-hf-layout`.

## 4. Verification & CV Flywheel Stack

- **VUV v2 Static Validators (`crates/vox-codegen/src/web_ir/`):** Pure Rust arena walkers + box solver + `examples/forbidden/` (`forbidden_corpus_test.rs`).
- **Runtime CV Core (Reused, Never Duplicated):** `crates/vox-gui/ui/src/lib/cvFlywheel.ts`, `e2e/review/audits.ts` (35 `GuiDomAuditMetrics`), `e2e/review/vlmVisionFlywheel.ts`, `crates/vox-orchestrator-mcp/src/visus_review/` (SHA-256 cache + JSON defect parser), and `AxisDrive` / `vox-plugin-browser` CDP.
