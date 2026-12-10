---
phase: 608
milestone: v11.0
workstream: vuv-svelte-tauri-flywheel-v110
reviewed: "2026-12-08"
depth: deep
status: all_findings_resolved
fix_receipt: 608-REVIEW-FIX.md
summary:
  critical: 22
  warning: 26
  info: 10
---

# Milestone `v11.0` (`Phases 599–608`) Adversarial Code & Security Review (`608-REVIEW.md`)

Scope: Full Milestone `v11.0` source delta across Compiler, VUV v2 WebIR validators, `vox import-ui` / `vox import-types`, `Target::SvelteTs` (`vox-codegen-svelte`), Turnkey Tauri 2 (`vox-codegen-ts`, `vox-tauri-codegen`), Apple Silicon `oMLX` + Candle->MLX exporter, Clutch-Aware In-Chat CV Flywheel (`vox-orchestrator-mcp`, `ChatCvFlywheelReceipt.tsx`), MENS Spoke Governance & Held-Out Suites, and VoxAxis `.vox` VUV v2 Self-Hosting.

---

## Critical Findings (`22`)

### Compiler, VUV v2, Lifter, Svelte 5 & Tauri 2 (`CR-C01..C11`)
- **CR-C01 (`crates/vox-codegen/src/ui_lifter.rs:555-624, 807-829`):** Infinite loop (100% CPU hang) on `<!DOCTYPE html>`, `<=` comparisons, or unclosed `{` when neither `<` nor `{` sub-parser advances `*pos`.
- **CR-C02 (`crates/vox-codegen/src/ui_lifter.rs:790-805, 863-872`):** Mid-codepoint UTF-8 byte-slice panic (`s[i..]`, `src[*pos..]`) on non-ASCII JSX expressions or attributes.
- **CR-C03 (`crates/vox-codegen/src/type_importer.rs:397-410`):** `extract_svelte_inline_props` uses `rfind(':')`, matching the last property's colon instead of the destructuring annotation colon on all non-empty inline Svelte 5 `$props()` types.
- **CR-C04 (`crates/vox-codegen/src/type_importer.rs:263-308`):** `strip_ts_comments` widens raw bytes via `b as char`, corrupting all multi-byte UTF-8 into Latin-1 mojibake.
- **CR-C05 (`crates/vox-codegen/src/type_importer.rs:584, 788-795`):** Anonymous inline object/tuple types (`{ payload: any }`, `[string, any]`) and index signatures bypass zero-`any` enforcement and emit invalid `.vox`.
- **CR-C06 (`crates/vox-codegen/src/web_ir/validate_palette.rs:164-182, 260-311`):** `walk_palette_matrix` resolves foreground hex once outside the 4-theme loop instead of looking up per-theme `reg.theme_profiles[theme_name]`, falsely rejecting theme-adaptive semantic tokens.
- **CR-C07 (`crates/vox-codegen-svelte/src/stores.rs:58-66, 88-92, 119-133, 158-167`):** `qualify_this_reads` checks whole-string `s == *name`, omitting `this.` on all compound `$derived` and `$effect` expressions and omitting `Derived` members + block statements in `connect()`.
- **CR-C08 (`crates/vox-codegen-svelte/src/component.rs:158-168`, `stores.rs:102`):** `OnStream` emits `const <binding> = undefined;` paper stub (`AGENTS.md` zero-stub violation) instead of subscribing to the generated stream helper or rejecting unsupported constructs cleanly.
- **CR-C09 (`crates/vox-codegen-svelte/src/component.rs:630-640, 851-891, 1029-1036, 1078-1080`):** Child and `extern` components invoked via `HirExpr::Call` emit `{Child(...)}` instead of `<Child ... />`, and dynamic `class` expressions produce unescaped nested double quotes.
- **CR-C10 (`crates/vox-codegen-ts/src/vox_client.rs:191-204, 352, 386`, `tauri_commands_emit.rs:73-88, 138-140`):** Checks removed Tauri v1 `window.__TAURI_INVOKE__` instead of Tauri v2 `window.__TAURI_INTERNALS__?.invoke` (causing all Tauri 2 calls to fall back to dead HTTP `fetch`), and omits `onEvent` `Channel` in one-shot `@live` command wrappers.
- **CR-C11 (`crates/vox-codegen-ts/src/route_manifest.rs:258-299`):** `emit_route_path_builder` emits invalid TS syntax `${id?}` on optional route params (`:id?`) and omits `encodeURIComponent`.

### Runtime, Security, oMLX, CV Flywheel & Corpus (`SEC-C01..C11`)
- **SEC-C01 (`crates/vox-actor-runtime/src/llm/embed.rs:157-185, 261-278`, `crates/vox-config/src/resolve_egress.rs:67-76, 90, 206`):** Cross-origin cloud API key exfiltration when `llm_rerank`, `llm_embed`, or `resolve_egress` falls back to `omlx_rerank_url()` or `openrouter_*_url()` while attaching another provider's Clavis API key.
- **SEC-C02 (`crates/vox-ml-cli/src/commands/mens/preflight.rs:145-150, 177-185`):** `targets_apple_metal_gpu` misses default `--device best` / `default` / `mps` on macOS, and `preflight_omlx_metal_residency` fails open on HTTP `401`/`429`/`503`, malformed JSON, and `800ms` busy timeouts.
- **SEC-C03 (`crates/vox-gui/src/commands/chat_turn.rs:362-406`):** `maybe_auto_bootstrap_local_mens` ignores active `oMLX` on `:8000`, auto-spawning `vox mens serve` on Metal and violating 1-GPU mutual exclusion.
- **SEC-C04 (`crates/vox-plugin-mens-candle-core/src/mlx_export.rs:81-113`):** Tied `lm_head` mapped via `base_key_map` onto `model.embed_tokens.lora_a`/`b` with transposed linear shapes; iterates `base_key_map` instead of `manifest.layer_order`; overwrites duplicate keys silently.
- **SEC-C05 (`crates/vox-orchestrator-mcp/src/chat_tools/chat/cv_flywheel.rs:279-292`):** Unchecked `w * h * 4` `usize` overflow and unbounded `Vec::with_capacity` in `compute_rgba_frame_cv_metrics`.
- **SEC-C06 (`crates/vox-llm-egress/src/wire.rs:1280-1302`):** `rerank_once` returns unchecked out-of-bounds and duplicate `index` values.
- **SEC-C07 (`crates/vox-hf-layout/src/lib.rs:273-290, 334-345, 674-682`):** Zero-dimension division-by-zero panics, `layer_types.len() != num_hidden_layers` out-of-bounds panic, and missing `validate_supported_hf_config` call in `stacked_causal_config_from_path` / `gpt2_config_from_path`.
- **SEC-C08 (`crates/vox-orchestrator-mcp/src/chat_tools/chat/cv_flywheel.rs:968-1086`):** Stage 2 sends a 1x1 synthetic blank pixel to paid VLMs when `frame_probe` is `None`, spoofs `0.92` pass score when `llm_chat` fails, falsely converges on `ReviewDecision::Cached` failure entries, and pairs cross-file `prior_flawed` records into Auto-DPO.
- **SEC-C09 (`crates/vox-orchestrator-mcp/src/chat_tools/chat/cv_flywheel.rs:781-846`):** `harvest_cv_flywheel_auto_dpo` fails open when `HeldoutFirewall` is unavailable, omits checking `flawed_code`, and stamps `.tsx`/`.svelte`/forbidden `.css` files into `OrganicSpokeKind::VoxLang` with injected `/* directive: ... */` suffixes.
- **SEC-C10 (`crates/vox-gui/ui/src/components/surfaces/Chat/ChatCvFlywheelReceipt.tsx:68-75, 124-144`):** Unvalidated `<img src>` URIs from `TurnEventDto` allow blind WebView SSRF / tracking pixels / `data:image/svg+xml`.
- **SEC-C11 (`crates/vox-corpus/src/corpus/{v11_heldout_suites.rs,v11_spoke_corpora.rs}`):** Unit tests non-atomically overwrite tracked `mens/data/...` files during `cargo test`, `evaluate_mcnemar_gate` fails open on `NaN`, `arch_c_05` panics on UTF-8 `&trimmed[..3]`, `arch_c_01`/`02` misname toy hashes `"blake3"`, and `arch_c_37` teaches unescaped JSON string formatting.

---

## Warning Findings (`26`)

- **CR-W01 (`gui_vuv_sync.rs`):** Unit test runs `write = true` on tracked repo files; `host_tsx` checks skipped on `write = true` and `has_import` is tautological; YAML paths lack `..`/absolute guard.
- **CR-W02 (`ui_lifter.rs`):** Emoji variation selector `\u{FE0F}` / ZWJ `\u{200D}` left behind after emoji-to-icon lifting, failing `vox/vuv/banned-glyph`.
- **CR-W03 (`ui_lifter.rs`, `web_ir/mod.rs`):** Svelte `{:else if}` and nested braces in `{#if}`/`{#each}` mishandled; stray top-level closing tags truncate output; `WebIrDiagnostic::severity()` out of sync with `validate::is_advisory_diagnostic`.
- **CR-W04 (`type_importer.rs`):** Inline object return types truncated at first `{`; `<script>` check triggers on `.ts`/`.tsx` comments/JSX; `find_top_level_char` ignores string quotes.
- **CR-W05 (`cv_digest.rs`):** `count_compact_tokens` undercounts hyphenated/long/CJK runs vs BPE (`<= 250`-token bound).
- **CR-W06 (`validate_layout.rs`):** `parse_dim_px` accepts `NaN`/negative floats and misses `"pt"`; `safe_area=false` triggers mobile `375px` budget; nested container intrinsic width returns `0.0`.
- **CR-W07 (`validate_totality.rs`, `validate_typography.rs`, `validate_palette.rs`, `lower.rs`):** `walk_contrast` skips `Fragment`/`Conditional`/`Loop`; `validate_totality` misses `invoke<` and `behavior_nodes`, while `lower.rs` misses camelCase `onClick`; `validate_typography` misses text kwargs and `rem` sub-floor sizes.
- **CR-W08 (`vox-codegen-svelte`):** Merged `$effect` breaks `on_mount` once-only semantics; 12 VUV v2 primitives missing in `map_svelte_tag`; `EmissionProfile` diagnostics discarded in `mod.rs`; `routes.rs` uses `any`, `[id]` for optional `:id?`, and drops parent route prefix.
- **CR-W09 (`vox_client.rs`):** `$tauri` turns `VoxCommandError` into `"[object Object]"`; `subscribe_<name>` omits `voxApiBase()` and swallows user callback errors; `emit_unsupported_endpoint` omits `?` on optional fields.
- **CR-W10 (`vox-tauri-codegen/src/lib.rs`, `import_ui.rs`):** Capability projection misses shorthand `"fs"`/`"net"`/`"notify"` expansion; `vox import-ui --check` writes broken `.vox` output before failing.
- **CR-W11 (`HarnessHealthView.tsx`, `GsdStudioView.vox`):** Non-keyboard `<tr>` click with invalid `aria-selected`, `hasActiveDetail` desync, ignored `useVoxQuery` errors, inconsistent `regressions` KPI, and `GsdStudioView.vox` `1.0 - phases_ratio` false-100% open gauge on empty milestones.
- **SEC-W01 (`cv_flywheel.rs`):** `extract_ui_write_target` misses `"output_path"` (`vox_generate_code`), prefers partial edit snippets over post-write disk files, and bypasses `workspace_path` + `vox_bounded_fs`.
- **SEC-W02 (`cv_flywheel.rs`):** `select_stage2_visus_config` ignores `policy.vlm_route` tiers and does not probe local `oMLX` reachability before selecting it.
- **SEC-W03 (`cv_flywheel.rs`):** Unbounded/unsanitized `surface_id` and VLM `findings` injected into prompts and tool observations without `sanitize_chatml` / length cap.
- **SEC-W04 (`inference.rs`, `resolve_egress.rs`):** `huggingface_hub_token` uses `resolve_env_only` instead of `resolve_secret`; `SnapshotCache` permanently caches empty `""` keys before vault unlock.
- **SEC-W05 (`inference.rs`, `embed.rs`):** `normalize_omlx_v1_base` accepts schemeless URLs and `resolve_omlx_subpath_url` appends `/v1/embeddings` onto `/v1/chat/completions`.
- **SEC-W06 (`wire.rs`):** `stream_once` and `stream_events_once` lack connect/idle timeouts while holding concurrency permits.
- **SEC-W07 (`wire.rs`):** Loopback `127.0.0.1`/`localhost` requests honor ambient `HTTP_PROXY` and follow redirects.
- **SEC-W08 (`embed.rs`):** `oMLX` fallback in `llm_embed` / `llm_rerank` does not trigger on HTTP `400`/`404`/`501` when only a chat model is loaded.
- **SEC-W09 (`embed.rs`, `wire.rs`):** Hardcoded `"https://router.huggingface.co/v1/embeddings"` in `embed.rs`; `wire.rs` detects OpenRouter/Anthropic via URL substring instead of `throttle_key` and ignores `search_limit`.
- **SEC-W10 (`spoke_policy_guard.rs`, `eval_spoke.rs`):** Owner path lacks `..`/absolute check; `mix-*.yaml` body `sources` unchecked; `eval_spoke.rs` missing `v11.0` `eval_suite` enum variants; raw `fs::read_to_string` instead of `vox_bounded_fs`.
- **SEC-W11 (`v11_heldout_suites.rs`, `decontaminate.rs`, `v11_spoke_corpora.rs`):** `RustArchBenchItem.hidden_tests` not executed against `reference`, omitted from `HeldoutFirewall` indexing, and DPO `rejected` omitted from firewall check.
- **SEC-W12 (`chat_turn.rs`):** `background_input` drops `cv_mode`, `cv_max_passes`, and `skill_exclusions`.
- **SEC-W13 (`protocol.rs`, `cv_flywheel.rs`):** `DriveSet::apply_set` case/trim asymmetry and `CvMode::parse` mapping `"none"`/`"disabled"` to `CvMode::Auto`.
- **SEC-W14 (`ChatCvFlywheelReceipt.tsx`, `ChatExecutionRail.tsx`):** `+1 CV Pass` and `Promote Baseline` events have no live listener wired in chat host.
- **SEC-W15 (`ChatCvFlywheelReceipt.tsx`, `ChatExecutionRail.tsx`):** Wipe loupe squishes `after` image via width resizing instead of `clip-path: inset(...)`, and `liveCvReceipt` leaks across session switches.
