# Stack Research

**Domain:** Unified Localization Engine (Paraglide JS 2.0 + Lingo.dev + `vox-l10n`) Across Vox Axis GUI, CLI/Compiler/LSP & `voxlang.org`
**Researched:** 2026-12-24
**Confidence:** HIGH

## Recommended Stack

Adapted from external-narrative-app `v11.1` ("Unified Game Localization Engine") and constrained to Vox's actual React 19 + Vite 8 + Tauri 2, Rust workspace, and Astro 7.4 + Starlight 0.42 stack.

### Core Technologies

| Surface | Technology | Version / Spec | Purpose | Why Recommended |
|---|---|---|---|---|
| **Axis GUI (`crates/vox-gui/ui/`, `vox-axis`)** | `@inlang/paraglide-js` | `^2.x` (CLI prebuild) | Compile-time tree-shaken type-safe `m.*()` message functions across 484 TSX files and 32 `SURFACE_REGISTRY` screens | Zero runtime ICU parser weight; CLI codegen (`paraglide-js compile`) avoids webpack/bundler coupling on Vite 8 + Tauri 2 WKWebView (`base: './'`, no `crossorigin`). |
| **Axis GUI Message Schema** | `@inlang/plugin-message-format` | `^4.x` (inlang v2 format) | Canonical JSON message format supporting simple `{param}` and CLDR plural/select variants inside `project.inlang/settings.json` | Single shared JSON message schema across Paraglide JS 2.0, `@lingo.dev/cli`, and Rust `vox_foundation::l10n`. |
| **Axis GUI Locale Strategy** | `localStorage` / Tauri config + `preferredLanguage` + `baseLocale` | Zero URL rewrites | Active locale selection & persistence | Preserves Tauri 2 WKWebView `./assets/...` relative resolution and avoids rewriting desktop/SPA routes. |
| **Static UI JSON Sync** | `@lingo.dev/cli` + Lingo.dev MCP | Modern v1 (`@lingo.dev/cli`, `.lingo/config.json`, `.lingo/lock.json`) + `https://mcp.lingo.dev/main` | Deterministic content-hash delta translation for static UI JSON catalogs and IDE agent glossary inspection | Guarantees unchanged UI keys are never re-translated. **Explicitly avoids legacy `lingo.dev` CLI v0 (`i18n.json` / `i18n.lock`), which sunsets `2027-01-29`.** |
| **CLI / Compiler / LSP** | `vox_foundation::l10n` (module in existing L1 umbrella `crates/vox-foundation`) | Rust 2024, zero new deps | Compile-time embedded catalog lookup + ICU simple-param/plural interpolation across `vox-cli`, `vox-compiler`, and `vox-lsp` | Zero new crate edges (`vox ci crate-edges`), zero `Cargo.lock` churn, zero `layers.toml`/`fan-in-snapshot.v1.json` edits. Respects `VOX_LOCALE` / `LC_ALL` / `LANG` with hard English lock on `--json`, `--for-llm`, `CI=true`, and MCP. |
| **Rust & Markdown Delta Sync** | `vox l10n sync` | Via `vox_actor_runtime::llm` | Delta-only LLM translation for Rust diagnostic catalogs and `voxlang.org` Tier-A Markdown blocks | Honors `AGENTS.md` model-agnostic LLM boundary (zero direct vendor URLs/SDKs). Supports Flash-tier cloud models or `$0` local `oMLX` / `Qwen3.5`. |
| **Canonical Lockfile** | `contracts/l10n/l10n-lock.v1.json` | `vox_crypto::secure_hash` (BLAKE3 hex) | Cross-surface source-text + glossary hash lockfile for Rust templates and Markdown blocks | Calls `vox_crypto::hex_encode(&vox_crypto::secure_hash(...))` (never imports `blake3`/`sha2` directly). Pairs cleanly with `.lingo/lock.json` for static UI JSON. |
| **`voxlang.org` (`docs-astro/`)** | Astro `^7.4.0` + Starlight `^0.42.0` native `locales:` | Built-in i18n routing + Starlight UI translations | Multi-locale routing (`/zh-cn/`, `/ja/`, `/ko/`, `/es/`, `/pt-br/`, `/de/`, `/fr/`) for Starlight UI chrome and Tier-A public onboarding docs (~25–30 pages) | Uses Starlight's native fallback-to-English behavior for untranslated docs so `starlight-links-validator` and the remaining ~1,200 engineering/archive pages stay untouched. |
| **Offline PR CI Gate** | `vox ci l10n-check` | `$0`, zero network | Verifies missing keys, lockfile drift, `{param}` / ICU brace parity, CLI flag preservation, and DNT glossary adherence | Enforces localization correctness on every PR without burning API tokens in CI. |

### Supporting Contracts & Tools

| Contract / Tool | Location | Purpose |
|---|---|---|
| Locale registry SSOT | `contracts/l10n/locales.v1.json` | Canonical Tier-1 metadata (`en`, `zh-Hans`, `ja`, `ko`, `es`, `pt-BR`, `de`, `fr`), aliases (`zh-CN` ↔ `zh-Hans`, `es-419` ↔ `es`), `<html lang>` BCP-47 tags, expansion ratios, script hints. |
| Glossary / DNT lock | `contracts/l10n/glossary.v1.yaml` | Do-Not-Translate terms (`Vox`, `VoxAxis`, `MENS`, `Populi`, `Clavis`, `VUV`, `AQVAEDUCTUS`, `VRBS ROMA`, `.vox`), CLI flags, and preferred technical translations per locale. |
| Tier-A docs allowlist | `contracts/l10n/docs-tier-a.v1.yaml` | Explicit allowlist of ~25–30 public onboarding/tutorial/journey/top how-to pages eligible for translation on `voxlang.org`. |
| Shared message catalogs | `contracts/l10n/messages/{namespace}/{locale}.json` | Namespaced catalogs (`axis`, `vuv`, `cli`, `compiler`, `lsp`, `docs_ui`) consumed by both Paraglide JS 2.0 and `vox_foundation::l10n`. |
| Visual & overflow tests | `@playwright/test` (`^1.62.1` in `vox-gui/ui`, `^1.63.0` in `docs-astro`) | Multi-locale CJK glyph rendering, `+35%` Latin expansion clipping checks, and zero-raw-key assertions. |

## What NOT to Use

| Avoid | Why | Use Instead |
|---|---|---|
| Legacy `lingo.dev` CLI v0 (`i18n.json` / `i18n.lock`) | Sunsets `2027-01-29` along with its V1 API dependencies | `@lingo.dev/cli` (`.lingo/config.json` + `.lingo/lock.json`) |
| Direct vendor SDK / hardcoded URLs in `vox l10n sync` | Violates `AGENTS.md` model-agnostic LLM boundary (`vox-code-audit` `llm_provider_call`) | `vox_actor_runtime::llm` |
| Runtime-heavy ICU parser packages inside `crates/vox-foundation` | Unnecessary compile bloat for a thin L1 umbrella crate | Minimal pure-Rust simple-param + plural formatter over compile-time embedded JSON |
| URL-prefix `[locale]` routing inside Tauri 2 Axis GUI | Breaks WKWebView `base: './'` asset protocol resolution | `localStorage` / Tauri config locale strategy |
| Translating inside PR CI | Unbounded token spend and flaky CI runs | Offline `$0` `vox ci l10n-check` in CI; explicit `vox l10n sync` / `@lingo.dev/cli` outside CI |
| Translating `capabilityIndex.generated.ts` (1.04 MB) raw schemas | Huge token cost and breaks deterministic tool/command contracts | Keep raw schemas English; localize UI group/surface labels only |
