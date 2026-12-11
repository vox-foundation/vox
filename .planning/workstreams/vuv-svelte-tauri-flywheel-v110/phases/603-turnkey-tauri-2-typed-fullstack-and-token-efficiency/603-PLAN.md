# Phase 603 Plan — Turnkey Tauri 2 Typed Full-Stack & Token Efficiency (`TAURI2-01..05`, `TOK-01..04`)

1. **Typed Tauri 2 IPC & Capabilities (`TAURI2-01..04`):**
   - `crates/vox-codegen/src/codegen_rust/emit/mod.rs`: Typed `<Name>Request`, `VoxCommandError`, `Channel<T>` on `@live`, capability-driven plugin wiring in `Cargo.toml` / `main.rs`.
   - `crates/vox-tauri-codegen/src/lib.rs`: `tauri_permissions_for_capabilities` & `serialize_tauri_default_capability_json`.
   - `crates/vox-codegen-ts/src/{tauri_commands_emit.rs,vox_client.rs,emitter.rs}` & `crates/vox-codegen-svelte/src/mod.rs`: Typed `commands.ts`, `vox-api.ts`, and `vox-runtime.ts` barrels (`TOK-02`).
2. **Token Efficiency (`TOK-01`, `TOK-03`, `TOK-04`):**
   - `crates/vox-cli-research/src/pipeline.rs` + `crates/vox-cli/src/commands/check.rs`: compact single-line `--for-llm` mode.
   - `crates/vox-codegen/src/cv_digest.rs` & `crates/vox-codegen/src/syntax_k.rs`: `<= 250`-token CV Stage 1 digest serializer, 5-fixture v11 baseline (`contracts/eval/syntax-k-v11-baseline.json`), and `vox ci syntax-k-check`.
3. **Standalone Workbench (`TAURI2-05`):**
   - Wire `vox build --target=svelte-ts --backend=rust-tauri` cleanly (`crates/vox-cli/src/commands/build.rs`), materialize `examples/golden/svelte_tauri_workbench/`, and verify real compilation (`cargo check`, `tsc --noEmit`, `vite build`).
