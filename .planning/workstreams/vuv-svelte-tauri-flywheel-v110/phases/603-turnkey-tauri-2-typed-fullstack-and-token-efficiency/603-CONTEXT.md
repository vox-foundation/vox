# Phase 603 Context — Turnkey Tauri 2 Typed Full-Stack & Token Efficiency (`TAURI2-01..05`, `TOK-01..04`)

**Workstream:** `vuv-svelte-tauri-flywheel-v110`
**Requirements:** `TAURI2-01`, `TAURI2-02`, `TAURI2-03`, `TAURI2-04`, `TAURI2-05`, `TOK-01`, `TOK-02`, `TOK-03`, `TOK-04`
**Locked Decisions Applied:** `A1` (SSOT auto-accept), `A2` (zero Cargo.lock additions / zero crate-edges violations), `A3` (never mutate git state or touch concurrent `v10.5` edits in `crates/vox-gui/ui/`).

## Design Summary
1. Replace untyped `request: serde_json::Value` & `Result<T, String>` in `emit_tauri_command` with typed `<Name>Request` structs, `VoxCommandError { code, message, retryable }`, and `tauri::ipc::Channel<Item>` parameters for `@live` streaming queries.
2. Project `RequiredRuntimeCapabilities` + `contracts/capability/runtime-capabilities.v1.yaml` into `src-tauri/capabilities/default.json` and plugin deps (`fs`, `dialog`, `notification`, `http`, `shell`, `vox-tauri-stt`).
3. Emit typed `commands.ts` + unified `vox-api.ts` & `vox-runtime.ts` barrels across both React (`vox-codegen-ts`) and Svelte (`vox-codegen-svelte`).
4. Implement compact single-line `--for-llm` diagnostics (`<= 80%` tokens), deterministic `<= 250`-token Stage 1 CV repair digests (`cv_digest.rs`), `syntax_k.rs` v11 baseline ratchets (`contracts/eval/syntax-k-v11-baseline.json`), `vox build --target=svelte-ts --backend=rust-tauri`, and standalone `examples/golden/svelte_tauri_workbench/`.
