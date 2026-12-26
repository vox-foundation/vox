# Milestone `v12.2` Verification Report — Unified Localization Engine

**Workstream:** `unified-localization-engine-v122`
**Date:** 2026-12-25
**LLM Spend Cap:** `$5.00 USD` (estimated spend **~$0.90–$1.40** via OpenRouter `~google/gemini-flash-latest`; static catalogs `$0.00`)
**Overall Status:** **Complete** — all static catalogs (945/945), Rust core/CLI/CI gates, VUV `.vox` TSX generation (7/7), `docs-astro` chrome, and **196/196** Tier-A Markdown files across all 7 target locales (**9,742 / 9,758 blocks = 99.84%**, 16 oversized/strict-backtick blocks safely retained in English) are verified.

## Surface Parity Matrix

| Surface | Implementation | Translations | Verification | Status |
|---|---|---|---|---|
| **Contracts** (`contracts/l10n/`) | `locales.v1.json`, `glossary.v1.yaml`, `docs-tier-a.v1.yaml`, `l10n-lock.v1.json` | 48/48 JSON catalogs (6 × 8 locales, **945** target entries) | `l10n-check OK (48 files, 945 entries)`; `l10n status` (**42/42 rows fresh, `stale=0`**); `catalog.v1.yaml` (`107 0`); `command-registry.yaml` (`47 0`) | **Verified** |
| **Axis GUI** (`crates/vox-gui/ui/`) | Paraglide JS 2.0, `LocaleProvider`, `<LocaleSwitcher />`, CJK CSS, `surfaceLabels`, `vuvLabels`, `Sidebar`, `ParentSurface`, `SettingsView` | `axis` (36 × 7) + `vuv` (76 × 7) compiled into `src/paraglide/` | `paraglide:compile` (**0 warnings**); Vitest (**19/19** incl. real `ja`/`zh-Hans`/`de`); `ParentSurface` (**3/3**); `ui --dry-run` (**0 delta, 0 tokens**) | Unit-verified; Playwright blocked by pre-existing `FreePoolRiskStrip.tsx` / `RomanSurfaceHeader.tsx` |
| **VUV `.vox` Decks** (`crates/vox-gui/vox_src/`) | All 7 decks parameterized via typed `str` props; all 7 hosts wired (incl. both `HarnessHealthView.tsx` mounts) | 76 keys × 7 target locales | `gui-vuv-sync --write` + `--check` → **`gui-vuv-sync OK (7 surfaces)`** | **Verified** |
| **Rust Core** (`vox-foundation`, `vox-compiler`, `vox-lsp`, `vox-cli-research`) | `vox_foundation::l10n` (CLDR plurals, alias normalization, `VOX_CLI_GLOBAL_JSON`/`VOX_MCP`/`CI` English locks) | `cli` (4 × 7), `compiler` (1 × 7), `lsp` (1 × 7) | `vox-foundation` (**7/7**), `vox-compiler` (**1/1**), `vox-lsp` (**1/1**), `rust --dry-run` (**0 delta, 0 tokens**) | **Verified** |
| **CLI Engine & CI Gate** (`vox-cli`, `vox-cli-ci`) | `execute_delta_concurrent` (`Semaphore` + `JoinSet`, `--concurrency`), per-locale `locale_term_pins`, `clean_frontmatter_value`, `has_unbalanced_braces`, trimmed `plan_docs_delta` freshness | Routed strictly through `vox_actor_runtime::llm::llm_chat` | `vox-cli --lib l10n` (**29/29**, 0.05s); `command_catalog_paths_baseline` (**1/1**, 0.07s); `operations-sync --target cli --write` (exit 0); `l10n-check` (exit 0) | **Verified** |
| **Docs Chrome** (`docs-astro/`) | Starlight 8-locale routing, `setup-content.mjs`, `remark-doc-links.mjs`, `SiteTitle.astro`, `Banner.astro`, `routeData.ts`, `sidebar.mjs` BCP-47 translations | `docs_ui` (17 × 7) | Full Starlight build (**7,643 pages**, Pagefind 7,661 HTML, all links valid); `l10n-locales.spec.ts` (**2/2**); `llms.spec.ts` (**3/3**); unit tests (**28/28**) | **Verified** |
| **Docs Tier-A Content** (`docs/i18n/<slug>/`) | 28-page allowlist in `docs-tier-a.v1.yaml`, pipeline/CI exemptions wired | **196/196** files (`de`, `es`, `fr`, `ja`, `ko`, `pt-br`, `zh-cn`) | **`9,742 / 9,758` blocks fresh (99.84%)**; `docs --dry-run` → `delta_items=16 skipped_fresh=9742 estimated_tokens=9760` | **Complete** |

## Tier-A Docs Sync Per-Locale Breakdown (`openrouter` / `~google/gemini-flash-latest`)

| Locale | Starlight Dir | Fresh / Total | Failed (EN Fallback) | Duration |
|---|---|---|---|---|
| `ja` | `docs/i18n/ja/` | `1,392 / 1,394` | `2` | `13m29s` (24×; 56 frontmatter lines unwrapped) |
| `zh-Hans` | `docs/i18n/zh-cn/` | `1,394 / 1,394` | `0` | `10m42s` (32×) |
| `ko` | `docs/i18n/ko/` | `1,392 / 1,394` | `2` | `12m5s` (32×) |
| `es` | `docs/i18n/es/` | `1,393 / 1,394` | `1` | `11m4s` (32×) |
| `pt-BR` | `docs/i18n/pt-br/` | `1,394 / 1,394` | `0` | `10m28s` (32×) |
| `de` | `docs/i18n/de/` | `1,386 / 1,394` | `8` | `13m14s` (32×) |
| `fr` | `docs/i18n/fr/` | `1,391 / 1,394` | `3` | `11m2s` (32×) |
| **Total** | **7 dirs, 196 files** | **`9,742 / 9,758` (99.84%)** | **`16`** | — |

## Verified Bug Fixes Shipped During Sync
1. **Concurrent per-locale execution (`delta.rs`, `l10n.rs`):** Added `execute_delta_concurrent` (`tokio::sync::Semaphore` + `JoinSet`) and replaced literal `"target"` with per-locale `system_prompts` so `locale_term_pins` reach the LLM (>10× speedup).
2. **Frontmatter double-prefix (`markdown_blocks.rs`):** Added `clean_frontmatter_value` to strip echoed `title:`/`description:` prefixes and outer quotes before `yaml_double_quote(...)`; cleaned all 28 `docs/i18n/ja/` files (`56` lines) at `$0`.
3. **Unbalanced MDX JSX lines (`markdown_blocks.rs`):** Added `has_unbalanced_braces` to pass bare `{`/`}` MDX lines through verbatim (eliminating 36/38 `ja` pilot failures).
4. **Docs freshness hashing (`l10n.rs`):** Fixed `plan_docs_delta` to compare `existing_raw.trim()` and accept valid `FrontmatterTranslatable` lock entries (`ja --dry-run` dropped from `delta_items=1435` to `delta_items=2`).
5. **Unrelated shared-worktree build fix (`graphify/mod.rs`):** Added missing `execution_profile: crate::command_catalog::classify_execution_profile(&path)` to unblock `cargo build -p vox-cli`.

## Pre-Existing Unrelated Failures (Not Touched)
- `vox-arch-check`: 0 errors in l10n files (1 pre-existing inversion `vox-ml-cli -> vox-plugin-mens-candle-core`, 6 pre-existing `raw-git-exec` in `vox-corpus` / `vox-ml-cli`).
- `Sidebar.test.tsx`: 32/34 passed (both language label tests passed; 2 failures in unrelated `SessionSidebarSection`).
- `SettingsView.test.tsx`: 16/16 failed from pre-existing `ReferenceError: subtitle is not defined` in `RomanSurfaceHeader.tsx:119`.
- `vite build`: pre-existing missing `explainRouting` import in `FreePoolRiskStrip.tsx:3`.
