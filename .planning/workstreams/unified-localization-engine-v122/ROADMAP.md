# Roadmap: Vox `v12.2` — Unified Localization Engine

**Workstream:** `unified-localization-engine-v122`
**Milestone Goal:** Ship unified, low-token-spend developer & AI-builder localization across **7 Tier-1 target locales** (`zh-Hans`, `ja`, `ko`, `es`, `pt-BR`, `de`, `fr`) + `en` source for Vox Axis GUI (+ VUV `.vox` surfaces), CLI/Compiler/LSP, and `voxlang.org` Tier-A docs while keeping all machine/LLM contracts strictly English.

## Phases

- [x] **Phase 690: Canonical L10n Contracts, SHA-256 Lockfile, Placeholder/DNT Validator & Offline CI Gate** (`CORE-01..05`)
- [x] **Phase 691: Vox Axis GUI Paraglide JS 2.0, Multi-Script Typography, `@lingo.dev/cli` & VUV `.vox` Hooks** (`AXIS-01..05`)
- [x] **Phase 692: `vox_foundation::l10n` Module & LLM-Safe CLI / Compiler / LSP Localization** (`CLI-01..03`)
- [x] **Phase 693: `vox l10n sync` Delta Engine (`vox_actor_runtime::llm`) & Token-Budget Pre-Flight Controls** (`CLI-04`, `VER-01`)
- [x] **Phase 694: `voxlang.org` Starlight Multi-Locale Chrome & Tier-A Block-Hashed Docs Pipeline** (`DOCS-01..04`)
- [x] **Phase 695: 7-Locale Rollout, Playwright Visual/Overflow Audit, Cross-Repo Parity & LLM Linguistic Critique** (`VER-02..04` — complete: 945/945 catalog entries + 196/196 Tier-A Markdown files, 9,742/9,758 blocks = 99.84% fresh)

## Phase Details

### Phase 690: Canonical L10n Contracts, SHA-256 Lockfile, Placeholder/DNT Validator & Offline CI Gate
**Goal:** Establish the single-source-of-truth contracts, lockfile hashing, parity validators, and `$0` offline CI gate every downstream surface shares.
**Depends on:** None
**Requirements:** `CORE-01`, `CORE-02`, `CORE-03`, `CORE-04`, `CORE-05`
**Success Criteria:**
1. `contracts/l10n/{locales.v1.json,glossary.v1.yaml,l10n-lock.v1.json}` and initial `messages/{axis,vuv,cli,compiler,lsp,docs_ui}/en.json` exist and validate.
2. Parity validator rejects mutated `{param}` placeholders, broken ICU braces, fullwidth `｛｝`, altered CLI flags, and violated DNT glossary terms (unit-tested with negative cases).
3. `vox ci l10n-check` runs offline at `$0` and exits `0` on clean catalogs, non-zero on injected drift/missing key/broken placeholder.

### Phase 691: Vox Axis GUI Paraglide JS 2.0, Multi-Script Typography, `@lingo.dev/cli` & VUV `.vox` Hooks
**Goal:** Enable tree-shaken, WKWebView-safe localization across Vox Axis GUI and its 7 self-hosted VUV `.vox` surfaces with CJK/Latin-ext typography hygiene.
**Depends on:** Phase 690
**Requirements:** `AXIS-01`, `AXIS-02`, `AXIS-03`, `AXIS-04`, `AXIS-05`
**Success Criteria:**
1. `paraglide-js compile` emits `src/paraglide/` `m.*()` functions cleanly via CLI prebuild; Vite 8 + Tauri 2 build passes with `base: './'` and zero `crossorigin`.
2. `.lingo/config.json` + `.lingo/lock.json` (`@lingo.dev/cli`, not legacy v0) configured for static UI JSON catalogs.
3. Dynamic `<html lang>`, CJK font fallback stacks, `white-space: nowrap` badge guards, and persistent in-app locale switcher work without URL rewrites.
4. All 7 self-hosted Axis screens under `crates/vox-gui/vox_src/` (`src/generated/vuv/`) localize via typed `str` host props from `spec.host_tsx` with zero compiler/codegen changes (`vox ci gui-vuv-sync --check` green).

### Phase 692: `vox_foundation::l10n` Module & LLM-Safe CLI / Compiler / LSP Localization
**Goal:** Localize human-facing Rust CLI, compiler, and LSP output through a zero-new-edge `pub mod l10n;` inside the existing L1 `vox-foundation` umbrella crate while guaranteeing zero impact on machine-facing outputs.
**Depends on:** Phase 690
**Requirements:** `CLI-01`, `CLI-02`, `CLI-03`
**Success Criteria:**
1. `crates/vox-foundation/src/l10n/` (`pub mod l10n;`) compiles with zero new dependencies, zero `Cargo.lock` churn, and zero `layers.toml`/`crate-edges` changes; `cargo run -p vox-arch-check` passes with `0` errors.
2. Unit tests prove `VOX_LOCALE=ja` still emits strict English when `--json`, `--for-llm`, `CI=true`, or MCP mode is active.
3. `vox-cli` (`diagnostics.rs`), `vox-compiler` human messages, and `vox-lsp` user text render localized templates with clean fallback to `en`; error codes (`E0xxx`), subcommands, and flags stay English.

### Phase 693: `vox l10n sync` Delta Engine (`vox_actor_runtime::llm`) & Token-Budget Pre-Flight Controls
**Goal:** Build the model-agnostic delta translation CLI with strict pre-flight cost controls and retry-gated validation.
**Depends on:** Phase 690, Phase 692
**Requirements:** `CLI-04`, `VER-01`
**Success Criteria:**
1. `vox l10n sync` routes 100% of LLM calls through `vox_actor_runtime::llm` (passes `vox-code-audit` `llm_provider_call`).
2. `--dry-run` prints exact delta key/block counts and estimated token spend; `--max-tokens` aborts cleanly before exceeding budget.
3. Re-running `vox l10n sync --dry-run` after a clean sync reports `0` delta items and `0` estimated tokens.
4. Validator failures trigger up to 2 bounded retries with explicit error feedback and fail closed without updating the lockfile on persistent errors.

### Phase 694: `voxlang.org` Starlight Multi-Locale Chrome & Tier-A Block-Hashed Docs Pipeline
**Goal:** Ship multi-locale Starlight UI chrome and block-hashed Tier-A onboarding docs (~25–30 pages) while keeping ~1,200 engineering/archive docs and `llms.txt` English.
**Depends on:** Phase 690, Phase 693
**Requirements:** `DOCS-01`, `DOCS-02`, `DOCS-03`, `DOCS-04`
**Success Criteria:**
1. `contracts/l10n/docs-tier-a.v1.yaml` strictly scopes ~25–30 public onboarding/tutorial/journey/top how-to pages (`archive/`, `architecture/`, `adr/`, `contributors/`, `ci/`, `api/` rejected by `vox ci l10n-check`).
2. `docs-astro/astro.config.mjs` enables Starlight `locales:` for `en` + 7 Tier-1 targets with translated UI chrome.
3. Markdown block-level AST chunking writes localized pages to sibling `docs/i18n/<locale>/` (mounted by `docs-astro/scripts/setup-content.mjs`, keeping `docs/src/` 100% English) and preserves frontmatter keys, `<!-- kb:summary -->`, `.vox` code fences, `vox-diagram` fences, and MDX tags verbatim.
4. `astro build` passes `starlight-links-validator` cleanly and `llms-full.txt` / `llms-small.txt` remain English-only (`docs/i18n` exempted in `vox-doc-inventory`/`openwiki_heal`/CI `DOC_BANNED`).

### Phase 695: 7-Locale Rollout, Playwright Visual/Overflow Audit, Cross-Repo Parity & LLM Linguistic Critique
**Goal:** Complete the 7-locale rollout across all in-scope surfaces and verify runtime rendering, cross-repo parity, and linguistic quality.
**Depends on:** Phase 691, Phase 692, Phase 693, Phase 694
**Requirements:** `VER-02`, `VER-03`, `VER-04`
**Success Criteria:**
1. All 7 target locales (`zh-Hans`, `ja`, `ko`, `es`, `pt-BR`, `de`, `fr`) pass `vox ci l10n-check` (`0` errors) and `vox ci cross-repo-parity`.
2. Playwright multi-locale checks pass across Axis GUI and `voxlang.org` Tier-A pages (`ja`, `zh-Hans`, `ko`, `de`, `fr`) with dynamic `<html lang>`, zero raw keys, and zero horizontal overflow/clipping.
3. Final inline verification report includes token spend totals, surface parity matrix, side-by-side translation table, and per-locale LLM-as-Critic linguistic scores/notes.

## Progress

| Phase | Plans Complete | Status | Completed |
|---|---|---|---|
| 690. Canonical L10n Contracts & CI Gate | 2/2 | Verified (`l10n-check OK`, 48 files / 945 BLAKE3 entries) | 2026-12-25 |
| 691. Axis GUI Paraglide JS 2.0 & VUV Hooks | 2/2 | Verified (`paraglide:compile`, 19/19 Vitest, `gui-vuv-sync` 7/7) | 2026-12-25 |
| 692. `vox_foundation::l10n` & CLI/Compiler/LSP | 2/2 | Verified (`vox-foundation` 7/7, `vox-compiler` 1/1, `vox-lsp` 1/1) | 2026-12-25 |
| 693. `vox l10n sync` Delta Engine & Budget | 1/1 | Verified (`vox-cli` 29/29, 32× concurrent, per-locale prompts) | 2026-12-25 |
| 694. `voxlang.org` Starlight Tier-A Docs | 2/2 | Complete (196/196 files, 9,742/9,758 blocks = 99.84% fresh) | 2026-12-25 |
| 695. 7-Locale Rollout & Verification | 2/2 | Complete (`l10n-check OK`, `VERIFICATION-REPORT.md`) | 2026-12-25 |
