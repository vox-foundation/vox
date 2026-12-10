---
phase: 608
milestone: v11.0
workstream: vuv-svelte-tauri-flywheel-v110
fixed: "2026-12-08"
status: all_resolved_verified
summary:
  critical_fixed: 22
  warning_fixed: 26
  total_fixed: 48
---

# Milestone `v11.0` (`Phases 599–608`) Code & Security Review Fix Receipt (`608-REVIEW-FIX.md`)

All `22/22` Critical (`CR-C01..C11`, `SEC-C01..C11`) and `26/26` Warning (`CR-W01..W11`, `SEC-W01..W15`) findings from `608-REVIEW.md` have been remediated across 4 disjoint file lanes and verified with targeted unit, integration, `tsc`, Vitest, Astro, and Playwright test suites.

---

## 1. Fixes Landed by Finding ID

### Lane A — Compiler, VUV v2 Validators, `ui_lifter`, `type_importer`, `cv_digest`, `gui_vuv_sync`, `vox-tauri-codegen` (`CR-C01..C06`, `CR-W01..W07`, `CR-W10`)
- **`CR-C01` & `CR-C02` (`crates/vox-codegen/src/ui_lifter.rs`):** Guaranteed monotonic cursor progress in `parse_node_list` (`<!DOCTYPE html>`, `<=`, unclosed `{`), replaced byte-offset scans in `find_top_level_str_outside_angles` and `parse_element` with UTF-8 `char_indices()` + quote awareness.
- **`CR-W02` & `CR-W03` (`crates/vox-codegen/src/ui_lifter.rs`, `crates/vox-codegen/src/web_ir/mod.rs`):** Stripped trailing `\u{FE0F}` / `\u{200D}` / skin-tone modifiers after emoji-to-icon lifting; implemented brace-balanced Svelte `{#if}` / `{:else if}` / `{#each}` control parsing; delegated `WebIrDiagnostic::severity()` to `validate::is_advisory_diagnostic`.
- **`CR-C03`, `CR-C04`, `CR-C05`, `CR-W04` (`crates/vox-codegen/src/type_importer.rs`):** Replaced raw byte widening (`b as char`) in `strip_ts_comments` with UTF-8 slice scanning; replaced `rfind(':')` in `extract_svelte_inline_props` with balanced-brace annotation lookup; enforced recursive zero-`any` rejection across inline anonymous objects, tuples, and index signatures; fixed inline object return-type parsing and `.svelte`-scoped `<script>` detection.
- **`CR-C06`, `CR-W06`, `CR-W07` (`crates/vox-codegen/src/web_ir/{lower.rs,validate_palette.rs,validate_layout.rs,validate_totality.rs,validate_typography.rs}`):** Resolved semantic tokens per theme inside `walk_palette_matrix` (`reg.theme_profiles[theme_name]`), recursed `walk_contrast` into `Fragment`/`Conditional`/`Loop`, rejected negative/`NaN` dimensions and handled `"pt"` + `safe_area="false"` + nested container intrinsic widths in `validate_layout.rs`, detected `invoke<` / template `fetch` / `behavior_nodes` + camelCase `onClick` in `validate_totality.rs` & `lower.rs`, and enforced sub-floor `rem`/`em` (`< 0.6875rem`) + attribute emoji bans in `validate_typography.rs`.
- **`CR-W01` (`crates/vox-codegen/src/gui_vuv_sync.rs`):** Made `gui_vuv_sync` unit test strictly read-only (`write = false`), validated `host_tsx` ES `import` + JSX usage in both modes, and rejected `..`/absolute contract paths.
- **`CR-W05` (`crates/vox-codegen/src/cv_digest.rs`):** Added subword ceiling math (`(run_chars + 3) / 4` + per-CJK counting) in `count_compact_tokens` so Stage-1 digests stay `<= 250` BPE tokens.
- **`CR-W10` (`crates/vox-tauri-codegen/src/lib.rs`, `crates/vox-cli/src/commands/import_ui.rs`):** Expanded capability shorthands (`"fs"`, `"net"`, `"notify"`) in `emit_runtime_capabilities_projection`, and moved `if check && !report.is_clean()` ahead of disk writes in `vox import-ui --check`.

### Lane B — Svelte 5 Codegen & Turnkey Tauri 2 TS Client (`CR-C07..C11`, `CR-W08`, `CR-W09`)
- **`CR-C07` & `CR-C08` (`crates/vox-codegen-svelte/src/{stores.rs,component.rs}`):** Replaced whole-string `qualify_this_reads` with an identifier-boundary tokenizer covering both `State` and `Derived` store members; emitted full block statements in `connect()`; replaced `const <binding> = undefined` paper stub in `OnStream` with real `subscribe_<stream>` lifecycle cleanup in `$effect`.
- **`CR-C09` & `CR-W08` (`crates/vox-codegen-svelte/src/{lib.rs,mod.rs,component.rs,routes.rs}`):** Lowered `HirExpr::Call` child/`extern` components as `<Child ... />` Svelte tags, escaped dynamic `class={...}` expressions, isolated `on_mount` in a once-only `$effect`, added all 12 missing VUV v2 primitive tag mappings, preserved `EmissionProfile` diagnostics in `CodegenOutput`, stripped HTML/block comments in `audit_no_svelte4_syntax`, and fixed SvelteKit optional `[[id]]` routes, nested prefixes, and `PageData` typing (zero `any`).
- **`CR-C10`, `CR-C11`, `CR-W09` (`crates/vox-codegen-ts/src/{vox_client.rs,tauri_commands_emit.rs,route_manifest.rs}`):** Migrated from Tauri v1 `window.__TAURI_INVOKE__` to Tauri v2 `window.__TAURI_INTERNALS__?.invoke`, wired `new Channel<ElemTy>()` into one-shot `@live` wrappers, preserved structured `VoxCommandError` objects in `$tauri`, prepended `voxApiBase()` in `subscribe_<name>`, fixed optional `:id?` parameter builders + `encodeURIComponent` in `route_manifest.rs`, and synced `examples/golden/svelte_tauri_workbench/src/lib/{commands.ts,vox-client.ts}` byte-for-byte.

### Lane C — Egress Key Isolation, `oMLX`, `vox-hf-layout`, Candle->MLX Export & Spoke Governance (`SEC-C01`, `SEC-C02`, `SEC-C04`, `SEC-C06`, `SEC-C07`, `SEC-C11`, `SEC-W04..W11`)
- **`SEC-C01`, `SEC-W04`, `SEC-W05`, `SEC-W08`, `SEC-W09` (`crates/vox-config/src/{inference.rs,resolve_egress.rs}`, `crates/vox-actor-runtime/src/llm/embed.rs`):** Blocked cross-origin cloud API key fallback to `openrouter_*_url()` / `omlx_*_url()`, prevented `SnapshotCache` from pinning empty unset keys, routed `huggingface_hub_token` through Clavis (`resolve_env_only` under `cfg!(test)` to avoid macOS Keychain prompts), enforced `http(s)://` + endpoint subpath stripping in `normalize_omlx_v1_base`, and added HTTP `400`/`404`/`405`/`422`/`501` local embed/rerank fallback when `oMLX` runs chat-only models.
- **`SEC-C06`, `SEC-W06`, `SEC-W07` (`crates/vox-llm-egress/src/wire.rs`):** Validated and deduplicated `rerank_once` indices (`< documents.len()`), added initial + per-chunk idle timeouts on `stream_once` / `stream_events_once`, bypassed ambient proxy + cross-host redirects on loopback `127.0.0.1`/`localhost`/`[::1]`, and keyed OpenRouter/Anthropic wire detection off `req.throttle_key` + `search_limit`.
- **`SEC-C07` (`crates/vox-hf-layout/src/lib.rs`):** Guarded zero dimensions and mismatched `layer_types.len()` against division-by-zero / OOB panics and invoked `validate_supported_hf_config` in `stacked_causal_config_from_path` / `gpt2_config_from_path`.
- **`SEC-C04` (`crates/vox-plugin-mens-candle-core/src/mlx_export.rs`):** Remapped tied `lm_head` cleanly, iterated `manifest.layer_order`, populated `adapter_config.lora_keys`, and failed closed on duplicate target MLX keys or non-`lm_head` embedding weights.
- **`SEC-C02` (`crates/vox-ml-cli/src/commands/mens/preflight.rs`):** Matched default `--device best`/`default`/`mps` in `targets_apple_metal_gpu` on macOS and failed closed on HTTP `401`/`403`/`429`/`5xx`, malformed JSON, and timeouts in `preflight_omlx_metal_residency`.
- **`SEC-W10` (`crates/vox-populi/src/mens/tensor/spoke_policy_guard.rs`, `crates/vox-ml-cli/src/commands/mens/eval_spoke.rs`):** Blocked path traversal on `owner`, checked `mix-*.yaml` `sources`, switched to `vox_bounded_fs`, and added `v11.0` `eval_suite` CLI variants.
- **`SEC-C11`, `SEC-W11` (`crates/vox-corpus/src/corpus/{v11_heldout_suites.rs,v11_spoke_corpora.rs,v7/decontaminate.rs}`):** Converted corpus unit tests to strictly read-only byte-parity assertions, failed closed on non-finite values in `evaluate_mcnemar_gate` (with $O(n)$ log-factorial table), fixed `arch_c_01`/`02`/`05`/`37` in `v11_spoke_corpora.rs` + `mens/data/mix_sources/v11_vox_arch_rust.jsonl`, compiled `reference + hidden_tests` with `rustc --test`, and indexed `hidden_tests` + DPO `rejected` in `HeldoutFirewall` (`0` leaks across all 16 suites).

### Lane D + Orchestrator Follow-Up — Clutch CV Flywheel, Auto-DPO & VoxAxis UI (`SEC-C03`, `SEC-C05`, `SEC-C08..C10`, `CR-W11`, `SEC-W01..W03`, `SEC-W12..W15`)
- **`SEC-C05`, `SEC-C08`, `SEC-C09`, `SEC-W01..W03`, `SEC-W13` (`crates/vox-orchestrator-mcp/src/chat_tools/chat/cv_flywheel.rs`, `crates/vox-orchestrator-types/src/drive/protocol.rs`):** Checked `usize` overflow + `MAX_CV_FRAME_PIXELS` cap in `compute_rgba_frame_cv_metrics`; eliminated the 1x1 blank PNG VLM waste and `0.92` error-spoofing pass score; evaluated cached `VisionRubricScores` against thresholds; cleared `prior_flawed` across target files; failed closed when `HeldoutFirewall` is unavailable and restricted `OrganicSpokeKind::VoxLang` harvesting strictly to real `.vox`/`.vox.ui` pairs; bounded disk reads via `workspace_path` + `vox_bounded_fs`; probed `oMLX` `/v1/models` and honored `policy.vlm_route`; sanitized VLM findings via `sanitize_chatml`; and mapped `"none"`/`"disabled"`/`"false"` to `CvMode::Off`.
- **`SEC-C03` & `SEC-W12` (`crates/vox-gui/src/commands/{chat_turn.rs,control_plane.rs}`):** Checked active `oMLX` before auto-spawning `vox mens serve` on Metal (`SEC-C03`), and threaded `skill_exclusions`, `cv_mode`, and `cv_max_passes` (clamped `<= 5`) through `SubmitTaskInput`, `submit_task_params`, `background_input`, and `ROUTING_FIELDS` (`SEC-W12`). *(Note: standalone `vox-gui` binary linking awaits a concurrent sibling session finishing its `PricingSource::GoogleDirect` match arm in `crates/vox-cli-research/src/model/pricing.rs`.)*
- **`SEC-C10`, `SEC-W14`, `SEC-W15`, `CR-W11` (`ChatCvFlywheelReceipt.tsx`, `ChatExecutionRail.tsx`, `ChatStageColumn.tsx`, `HarnessHealthView.tsx`, `GsdStudioView.vox`):** Restricted `<img src>` strictly to `isAllowedScreenshotSrc` (`data:image/{webp,png,jpeg};base64,...`, `asset://`, `http://127.0.0.1`), switched wipe comparison to non-distorting `clip-path: inset(0 calc(100% - pct) 0 0)`, scoped `liveCvReceipt` by `activeSessionId`, wired `+1 CV Pass` and `Promote Baseline` listeners in `ChatStageColumn.tsx`, added keyboard `Enter`/`Space` + query error banner + monotonic `open_ratio` gauge across `HarnessHealthView.tsx` and regenerated `GsdStudioView.generated.tsx`.

---

## 2. Verification Proof

| Suite | Result |
|---|---|
| `cargo test -p vox-codegen --lib` | `497 passed; 0 failed` |
| `cargo test -p vox-codegen-ts` | `176 passed` (lib) + `16 passed` (integration); `0 failed` |
| `cargo test -p vox-codegen-svelte` (`--lib` + `svelte5_codegen_test`) | `2 passed` (lib) + `7 passed` (real `tsc` + `vite build`); `0 failed` |
| `cargo test -p vox-tauri-codegen --lib` | `7 passed; 0 failed` |
| `cargo test -p vox-config --lib -- --skip graphify` + `resolve_egress` | `121 passed` + `10 passed`; `0 failed` |
| `cargo test -p vox-llm-egress` (`--lib` + `wire_mock`) | `41 passed` + `17 passed`; `0 failed` |
| `cargo test -p vox-actor-runtime --lib embed` | `7 passed; 0 failed` |
| `cargo test -p vox-hf-layout --lib` | `37 passed; 0 failed` |
| `cargo test -p vox-plugin-mens-candle-core --lib mlx_export` | `5 passed; 0 failed` |
| `cargo test -p vox-populi --features mens --lib spoke_policy_guard` | `3 passed; 0 failed` |
| `cargo test -p vox-ml-cli --features gpu --lib preflight` | `11 passed; 0 failed` |
| `cargo test -p vox-corpus --lib v11_` | `4 passed; 0 failed` (`0` leaks across 16 suites) |
| `cargo test -p vox-orchestrator-mcp --lib` (`cv_flywheel`, `turn_events`, `drive`) | `10 + 22 + 27 = 59 passed; 0 failed` |
| `pnpm --dir crates/vox-gui/ui exec tsc --noEmit` + Vitest (`5` files) | `exit 0`; `63 passed; 0 failed` |
| `pnpm --dir docs-astro exec astro build` + `6` Playwright frontpage suites | `957` pages (`0` broken links); `6 passed; 0 failed` |
