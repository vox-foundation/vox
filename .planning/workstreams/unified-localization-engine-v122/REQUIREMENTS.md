# Requirements: Vox `v12.2` — Unified Localization Engine

**Defined:** 2026-12-24
**Workstream:** `unified-localization-engine-v122`
**Core Value:** Ship maintainable, low-token-spend developer & AI-builder localization across **7 Tier-1 target locales** (`zh-Hans`, `ja`, `ko`, `es`, `pt-BR`, `de`, `fr`) + `en` source on Vox Axis GUI, CLI/Compiler/LSP, and `voxlang.org` Tier-A docs without breaking LLM/CI machine contracts.

## v12.2 Requirements

### Core Contracts, Lockfile & CI Gate (`CORE`)

- [ ] **CORE-01**: Create `contracts/l10n/locales.v1.json` defining the 8 canonical Tier-1 locales (`en`, `zh-Hans`, `ja`, `ko`, `es`, `pt-BR`, `de`, `fr`), alias normalization (`zh-CN` ↔ `zh-Hans`, `es-419` ↔ `es`), Starlight URL slugs (`zh-cn`, `pt-br`), script tags, and expansion ratio budgets.
- [ ] **CORE-02**: Create `contracts/l10n/glossary.v1.yaml` locking Do-Not-Translate brand/syntax terms (`Vox`, `VoxAxis`, `MENS`, `Populi`, `Clavis`, `VUV`, `AQVAEDUCTUS`, `VRBS ROMA`, `.vox`), CLI flags, and preferred technical translations per locale.
- [ ] **CORE-03**: Define `contracts/l10n/l10n-lock.v1.json` schema and deterministic BLAKE3 content-hashing helpers calling `vox_crypto::hex_encode(&vox_crypto::secure_hash(...))` keyed by `(namespace, key_or_block_id, locale)` with `source_hash` and `glossary_hash` so unchanged strings never re-translate (never import `blake3` or `sha2` directly).
- [ ] **CORE-04**: Implement pure placeholder/ICU/flag/DNT parity validator rejecting mismatched `{param}` placeholders, broken ICU plural braces, fullwidth CJK bracket substitutions (`｛｝`), altered CLI flags, or violated DNT glossary terms.
- [ ] **CORE-05**: Add `$0` zero-network `vox ci l10n-check` verifying missing keys, lockfile staleness/drift, validator parity, and Tier-A docs allowlist compliance.

### Vox Axis GUI & VUV `.vox` Self-Hosting (`AXIS`)

- [ ] **AXIS-01**: Configure Paraglide JS 2.0 (`@inlang/paraglide-js` CLI prebuild + `@inlang/plugin-message-format`) emitting tree-shaken `src/paraglide/` `m.*()` functions with `localStorage` / `preferredLanguage` / `baseLocale` strategy (zero URL rewrites, preserving Vite 8 + Tauri 2 WKWebView `base: './'` and `tauri-strip-crossorigin`).
- [ ] **AXIS-02**: Configure `@lingo.dev/cli` (`.lingo/config.json` + `.lingo/lock.json`, avoiding legacy `lingo.dev` v0) and optional Lingo.dev MCP workflow strictly for static SFW UI JSON catalogs (`contracts/l10n/messages/{axis,vuv,docs_ui}/`).
- [ ] **AXIS-03**: Externalize core Axis shell, navigation, settings, status bar, and all 33 `SURFACE_REGISTRY` `viewKey` `navLabel` values into `contracts/l10n/messages/axis/en.json` -> `m.*()`, preserving `LEXICON` / `vox.lang=la` when `vox.locale === 'en'` and keeping raw `capabilityIndex.generated.ts` schemas English-invariant.
- [ ] **AXIS-04**: Add dynamic `<html lang>` updates on boot/switch, script-specific CJK/Latin-ext font fallback stacks (preventing Blink Han Unification), `white-space: nowrap` overflow guards on compact pills/badges, and an in-app locale switcher persisted across reloads.
- [ ] **AXIS-05**: Localize all 7 self-hosted Axis screens under `crates/vox-gui/vox_src/` (`src/generated/vuv/`) via typed `str` host props supplied by each `spec.host_tsx` (zero compiler/codegen changes; bypasses `vox-codegen-ts`'s unimplemented `extern fn` import emission).

### Rust CLI, Compiler, LSP & Delta Sync (`CLI`)

- [ ] **CLI-01**: Add `pub mod l10n;` (`crates/vox-foundation/src/l10n/{mod.rs,catalog.rs,format.rs,resolve.rs}`) inside the existing L1 utility umbrella `crates/vox-foundation` (zero new crate edges, zero `Cargo.lock` churn, zero `layers.toml`/`fan-in-snapshot.v1.json` changes) embedding canonical `cli`, `compiler`, and `lsp` message catalogs with simple-param + plural formatting and English fallback.
- [ ] **CLI-02**: Implement `resolve_locale()` reading `VOX_LOCALE` / `LC_ALL` / `LC_MESSAGES` / `LANG` with **unconditional `Locale::En` short-circuit** whenever `--json`, `--for-llm`, `CI=true`, or MCP server mode is active; prove via unit tests that `VOX_LOCALE=ja` emits English in every machine-facing mode.
- [ ] **CLI-03**: Wire `vox_foundation::l10n` into user-facing prose in `vox-cli` (`diagnostics.rs`, help/summary lines), `vox-compiler` human diagnostics, and `vox-lsp` hover/diagnostic text while keeping error codes (`E0xxx`), subcommands, flags, and MCP schemas strictly English.
- [ ] **CLI-04**: Implement `vox l10n sync` routed strictly through `vox_actor_runtime::llm` (model-agnostic boundary; supports Flash-tier cloud or `$0` local `oMLX`/`Qwen3.5`) with bounded validator auto-retry (max 2×) and fail-closed lockfile updates.

### `voxlang.org` Tier-A Docs (`DOCS`)

- [ ] **DOCS-01**: Author `contracts/l10n/docs-tier-a.v1.yaml` allowlisting ~25–30 public pages (`index.mdx`, `tutorials/`, `journeys/`, top `how-to/`), explicitly excluding `archive/`, `architecture/`, `adr/`, `contributors/`, `ci/`, and `api/`.
- [ ] **DOCS-02**: Store localized Tier-A pages under sibling `docs/i18n/<locale>/` (NOT inside `docs/src/`), mount them into `docs-astro/src/content/docs/<locale>/` in `docs-astro/scripts/setup-content.mjs`, and enable Starlight native `locales:` routing in `docs-astro/astro.config.mjs` (`en` root + `zh-cn`, `ja`, `ko`, `es`, `pt-br`, `de`, `fr`) with translated Starlight UI chrome sourced from `contracts/l10n/messages/docs_ui/{locale}.json`.
- [ ] **DOCS-03**: Implement Markdown block-level AST chunking and hashing in `vox l10n sync --surface docs` preserving YAML frontmatter keys, `<!-- kb:summary -->`, `.vox` code fences, `vox-diagram` fences, and MDX component tags verbatim.
- [ ] **DOCS-04**: Preserve English fallback for all ~1,200 non-Tier-A pages, keep `docs/src/` 100% single-source English, exempt `docs/i18n` in `vox-doc-inventory`/`openwiki_heal`/CI `DOC_BANNED`, keep `llms-full.txt`/`llms-small.txt` English-only, and ensure `astro build` + `starlight-links-validator` pass with zero broken links.

### Token-Budget Controls & End-to-End Verification (`VER`)

- [ ] **VER-01**: Add `--dry-run` pre-flight token estimator and `--max-tokens` hard cap to `vox l10n sync`; prove re-running sync on unchanged sources quotes `0` delta keys/blocks and `0` tokens.
- [ ] **VER-02**: Execute full 7-locale sync across Axis GUI chrome, CLI/Compiler/LSP templates, and `voxlang.org` Tier-A docs and pass `vox ci l10n-check` (`0` errors) plus `vox ci cross-repo-parity` (`vox` ↔ `vox-axis` ↔ `voxlang.org`).
- [ ] **VER-03**: Run Playwright multi-locale visual & overflow audit across key Axis surfaces and `voxlang.org` Tier-A pages in `ja`, `zh-Hans`, `ko`, `de`, and `fr` verifying correct CJK glyph lang tags, zero raw message keys, and zero horizontal clipping/overflow.
- [ ] **VER-04**: Perform direct LLM-as-Critic linguistic review across all 7 target locales (CLI diagnostics, Axis labels, and `voxlang.org` onboarding excerpts) documenting fluency, technical term consistency, DNT adherence, and any fixed defects.

## Traceability

| Requirement | Phase | Status |
|---|---|---|
| CORE-01..05 | Phase 690 | Pending |
| AXIS-01..05 | Phase 691 | Pending |
| CLI-01..03 | Phase 692 | Pending |
| CLI-04, VER-01 | Phase 693 | Pending |
| DOCS-01..04 | Phase 694 | Pending |
| VER-02..04 | Phase 695 | Pending |

**Coverage:** 22/22 requirements mapped (`100%`).
