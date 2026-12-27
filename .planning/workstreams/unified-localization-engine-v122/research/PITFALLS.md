# Pitfalls Research

**Domain:** Unified Localization Engine (Paraglide JS 2.0 + Lingo.dev + `vox-l10n` + Starlight)
**Researched:** 2026-12-24
**Confidence:** HIGH

## Critical Pitfalls

### Pitfall 1: Placeholder, ICU Brace & CLI Flag Mangling (Including Fullwidth CJK Brackets)

**What goes wrong:** LLMs translate `{player_name}` / `{path}` parameter names, drop plural branch keys (`one`/`other`), rewrite CLI flags (`--for-llm` → `--para-llm`), or substitute fullwidth CJK punctuation (`｛path｝`, `（--json）`), causing runtime interpolation failures, broken CLI hints, or malformed Starlight MDX.
**How to avoid:** Extract placeholder multisets, ICU AST branch variables, inline backtick code spans, and CLI flags before translation; validate 100% parity after LLM output; auto-retry failing items up to 2× with explicit diff feedback; fail closed in both `vox l10n sync` and `vox ci l10n-check`.
**Phase:** 690 (validator & CI gate), 693 (sync retry loop), 695 (7-locale audit).

---

### Pitfall 2: Breaking LLMs, Scripts & CI by Localizing Machine-Facing Surfaces

**What goes wrong:** Translating `--json` payloads, `--for-llm` compiler digests, `CI=true` output, error codes (`E0xxx`), or MCP tool schemas (`vox_*`) silently breaks agent parsers, snapshot tests, and cross-session tooling while inflating prompt tokens.
**How to avoid:** Centralize locale resolution inside `vox_foundation::l10n::resolve_locale()` with an unconditional `Locale::En` short-circuit when `--json`, `--for-llm`, `CI=true`, or MCP mode is active. Add unit tests proving `VOX_LOCALE=ja` still outputs English under every machine-facing flag.
**Phase:** 692 (`vox_foundation::l10n` resolution guard).

---

### Pitfall 3: Unbounded Token Spend Across 1,231 Docs or 1.04 MB `capabilityIndex.generated.ts`

**What goes wrong:** Pointing a translation CLI blindly at `docs/src/` (`1,231` files incl. `298` `archive/` and `505` `architecture/` files) or `capabilityIndex.generated.ts` (`1.04 MB`) burns tens of millions of tokens, translates deprecated/archived docs, and bloats git diffs on every commit.
**How to avoid:** Enforce `contracts/l10n/docs-tier-a.v1.yaml` as a hard allowlist (`~25–30` curated public pages), hash Markdown at the **block level** in `contracts/l10n/l10n-lock.v1.json`, require `--dry-run` pre-flight quotes and `--max-tokens` ceilings on `vox l10n sync`, and keep raw `capabilityIndex.generated.ts` schemas English-invariant.
**Phase:** 690 (allowlist + lockfile), 693 (`--dry-run` + `--max-tokens`), 694 (Tier-A docs pipeline).

---

### Pitfall 4: Tauri 2 / WKWebView Breakage From URL-Based Locale Routing or `crossorigin`

**What goes wrong:** Adding `/ja/...` URL prefixes or Vite plugins that emit `crossorigin` breaks Tauri 2 production bundles (`base: './'` in `crates/vox-gui/ui/vite.config.ts`) and leaves Axis blank inside WKWebView (asset protocol has no ACAO headers).
**How to avoid:** Use Paraglide JS 2.0 CLI prebuild (`paraglide-js compile` → `src/paraglide/`) with `strategy: ["localStorage", "preferredLanguage", "baseLocale"]` — zero URL rewriting, zero Vite bundler hook conflicts, preserving the `tauri-strip-crossorigin` plugin.
**Phase:** 691 (Axis GUI integration).

---

### Pitfall 5: CJK Han Unification & `+35%` Latin Expansion Overflow Across 32 Axis Surfaces

**What goes wrong:** Hardcoded `<html lang="en">` (`crates/vox-gui/ui/index.html`) triggers Blink Han Unification glyph substitution (wrong Kanji shapes in `ja` vs `zh-Hans` vs `ko`). Meanwhile German (`de`) and French (`fr`) run ~25–35% longer than English, causing pill wrapping, truncated headers, or horizontal scroll overflow in compact Axis rails/toolbars.
**How to avoid:** Dynamically update `document.documentElement.lang` on boot and locale switch, configure script-specific CSS font fallback stacks (`:lang(ja)`, `:lang(zh-Hans)`, `:lang(ko)`), set `white-space: nowrap; flex-shrink: 0` on compact status badges/pills, and assert zero overflow/clipping via Playwright across key Axis surfaces in `ja`, `zh-Hans`, `ko`, `de`, and `fr`.
**Phase:** 691 (CSS/typography) and 695 (Playwright visual/overflow audit).

---

### Pitfall 6: Legacy `lingo.dev` v0 Sunset (`2027-01-29`), Banned Crypto Imports & Crate-Edge Churn

**What goes wrong:** Adopting legacy `lingo.dev` CLI v0 (`i18n.json` / `i18n.lock`) creates an immediate sunset cliff (`2027-01-29`). Importing `blake3`/`sha2` directly trips `vox/crypto/banned-crate-import`, and creating a brand-new `crates/vox-l10n` crate triggers `vox ci crate-edges`, `fan-in-snapshot.v1.json`, and `layers.toml` `USER-AUTHORIZED-ONLY` gates.
**How to avoid:** Standardize strictly on `@lingo.dev/cli` (`.lingo/config.json` + `.lingo/lock.json`) for static UI JSON, use `vox_crypto::hex_encode(&vox_crypto::secure_hash(...))` for all lockfile hashing, and place `pub mod l10n;` inside the existing L1 `crates/vox-foundation` umbrella (already imported by `vox-cli`, `vox-cli-core`, `vox-compiler`, and `vox-lsp`).
**Phase:** 690 (`vox_crypto`), 691 (`@lingo.dev/cli`), and 692 (`vox_foundation::l10n`).
