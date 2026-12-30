# Project Research Summary

**Project:** Vox (`v12.2` — Unified Localization Engine Across Axis GUI, CLI/Compiler/LSP & `voxlang.org`)
**Domain:** Developer & AI-Builder Localization with Strict Token-Spend Control & LLM-Friendly Invariants
**Researched:** 2026-12-24
**Confidence:** HIGH

## Executive Summary

Vox currently has zero built-in localization across its Axis desktop GUI (`crates/vox-gui/ui/`: 484 TSX component/view files, 32 `SURFACE_REGISTRY` screens, 7 self-hosted VUV `.vox` screens), Rust CLI/Compiler/LSP (`crates/vox-cli`, `crates/vox-compiler`, `crates/vox-lsp`), and `voxlang.org` (`docs-astro/`: Astro 7.4 + Starlight 0.42 over `1,231` Markdown/MDX files). Adapting external-narrative-app's `v11.1` hybrid localization blueprint gives Vox a single maintainable, low-token-spend architecture tailored to developers and AI builders.

The design ships **7 Tier-1 target locales + `en` source** (`en`, `zh-Hans`, `ja`, `ko`, `es`, `pt-BR`, `de`, `fr`) using:
- **Paraglide JS 2.0** (`@inlang/paraglide-js` CLI prebuild + `@inlang/plugin-message-format`) for tree-shaken, WKWebView-safe `m.*()` message functions in Axis GUI and VUV `.vox` self-hosted surfaces.
- **`@lingo.dev/cli` + MCP** (modern `.lingo/config.json` + `.lingo/lock.json`, avoiding legacy CLI v0's `2027-01-29` sunset) for static UI JSON catalog syncing.
- **L1 `vox_foundation::l10n`** (`crates/vox-foundation/src/l10n/`, zero new crate edges or deps) embedding the same canonical JSON catalogs at compile time for `vox-cli`, `vox-compiler`, and `vox-lsp`, with a hard English lock on `--json`, `--for-llm`, `CI=true`, MCP schemas, error codes (`E0xxx`), and CLI flags.
- **`vox l10n sync`** routed strictly through `vox_actor_runtime::llm` (Flash-tier or `$0` local `oMLX`/`Qwen3.5`) with `vox_crypto::secure_hash` BLAKE3 content hashing (`contracts/l10n/l10n-lock.v1.json`) for Rust strings and **block-level** `voxlang.org` Tier-A Markdown deltas (~25–30 curated public pages stored in sibling `docs/i18n/<locale>/`).
- **Offline PR CI gate** (`vox ci l10n-check`, `$0`, zero network) enforcing missing keys, lockfile drift, `{param}`/ICU parity, CLI flag preservation, and DNT glossary compliance.

## Estimated Token Spend Model (Tier-1 = 7 Target Locales)

| Surface | Scope | One-Time Initial Sync | Estimated Cost (Flash-tier) | Local `oMLX` / `Qwen3.5` |
|---|---|---|---|---|
| **Axis GUI Chrome + VUV** | ~2,000 UI keys | ~0.25M–0.45M tokens | ~$0.08–$0.40 | `$0` |
| **CLI / Compiler / LSP** | ~500 diagnostic templates | ~0.05M–0.15M tokens | ~$0.02–$0.10 | `$0` |
| **`voxlang.org` Tier-A** | ~25–30 onboarding/tutorial/journey/top how-to pages + Starlight UI | ~0.50M–1.00M tokens | ~$0.20–$1.00 | `$0` |
| **Ongoing PR Deltas** | Hash-locked changed keys & MD blocks only | ~1K–5K tokens/PR | <$0.01/PR | `$0` |

## Roadmap Implications (`Phases 690–695`)

1. **Phase 690 (`CORE-01..05`):** Canonical `contracts/l10n/` SSOT, SHA-256/BLAKE3 lockfile schema, placeholder/ICU/flag/DNT validator, and `$0` offline `vox ci l10n-check`.
2. **Phase 691 (`AXIS-01..05`):** Axis GUI Paraglide JS 2.0 CLI prebuild, dynamic `<html lang>` + CJK font stacks + anti-overflow CSS, locale switcher, `@lingo.dev/cli` + MCP config, and VUV `.vox` codegen `m.*()` hooks.
3. **Phase 692 (`CLI-01..03`):** `pub mod l10n;` in existing L1 `crates/vox-foundation` (zero new crate edges) + `vox-cli` / `vox-compiler` / `vox-lsp` integration with hard English locks on machine-facing outputs.
4. **Phase 693 (`CLI-04`, `VER-01`):** `vox l10n sync` delta engine routed via `vox_actor_runtime::llm` with `--dry-run` pre-flight quotes, `--max-tokens` cap, and bounded validation retry.
5. **Phase 694 (`DOCS-01..04`):** `voxlang.org` Starlight native multi-locale chrome + Tier-A block-level hashed Markdown pipeline writing sibling `docs/i18n/<locale>/` (English fallback for ~1,200 non-Tier-A pages; `llms.txt` stays English).
6. **Phase 695 (`VER-02..04`):** Full 7-locale rollout, Playwright multi-locale visual/overflow audit across Axis + `voxlang.org`, cross-repo parity check, and direct LLM linguistic critique.

## Confidence Assessment

| Area | Confidence | Notes |
|---|---|---|
| Stack | HIGH | Verified against `crates/vox-gui/ui/package.json`, `vite.config.ts`, `index.html`, `docs-astro/astro.config.mjs`, `crates/vox-cli/src/diagnostics.rs`, and external-narrative-app `v11.1` research. |
| Scope & Token Budget | HIGH | Based on actual repo file counts (`484` TSX files, `1,231` docs files across verified directories, `1.04 MB` `capabilityIndex.generated.ts`). |
| Constraints & Guards | HIGH | Aligned with `AGENTS.md` (model-agnostic `vox_actor_runtime::llm`, `vox-arch-check` three-way parity, `vox ci cross-repo-parity`, no hand-edited generated files). |
