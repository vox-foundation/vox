# Feature Research

**Domain:** Unified Developer & AI-Builder Localization Across Axis GUI, CLI/Compiler/LSP & `voxlang.org`
**Researched:** 2026-12-24
**Confidence:** HIGH

## Feature Landscape

### Table Stakes (Required for `v12.2`)

| Feature | Why Expected | Complexity | Surface |
|---|---|---|---|
| **Canonical Tier-1 Locale Registry & Alias Resolution** | Consistent mapping across JS, Rust, Astro, and `<html lang>` (`zh-CN` ↔ `zh-Hans`, `es-419` ↔ `es`, `pt-BR`, `ja`, `ko`, `de`, `fr`, `en`) | LOW | `contracts/l10n/` |
| **Do-Not-Translate Glossary & Placeholder Parity Gate** | Technical brands (`Vox`, `VoxAxis`, `MENS`, `Populi`, `Clavis`), `.vox` keywords, CLI flags, `{param}`, and ICU plural braces must never be corrupted | MEDIUM | `contracts/l10n/` + `vox ci l10n-check` |
| **Compile-Time Tree-Shaken Axis GUI Chrome (`Paraglide JS 2.0`)** | Fast startup, type-safe `m.*()` keys, zero runtime parser overhead across 484 TSX files and 32 `SURFACE_REGISTRY` screens | HIGH | `crates/vox-gui/ui/` + `vox-axis` |
| **Dynamic `<html lang>`, CJK Font Stacks & Anti-Overflow Layout** | Prevents Blink Han Unification glyph mismatch on Japanese/Chinese/Korean and clipping on `+35%` German/French strings | MEDIUM | `crates/vox-gui/ui/` |
| **In-App Locale Switcher & Persistence** | Instant locale change persisted via `localStorage` / Tauri config without full URL rewrites or broken `./` asset URLs | LOW | `crates/vox-gui/ui/` |
| **VUV `.vox` Self-Hosted Screen Localization Hooks** | Ensures the 7 self-hosted Axis surfaces in `src/generated/vuv/` emit `m.*()` keys rather than staying hardcoded English | MEDIUM | `crates/vox-codegen-*` |
| **Zero-Heavy-Dep `crates/vox-l10n` L1 Crate** | Clean shared localization layer for `vox-cli`, `vox-compiler`, and `vox-lsp` respecting `layers.toml` | MEDIUM | `crates/vox-l10n` |
| **Hard LLM/CI English-Invariant Boundary** | `--json`, `--for-llm`, `CI=true`, MCP tool schemas (`vox_*`), subcommand/flag names, and error codes (`E0xxx`) remain strictly English | MEDIUM | `vox-cli`, `vox-compiler`, `vox-lsp` |
| **Deterministic Delta Translation (`vox l10n sync` + `@lingo.dev/cli`)** | Unchanged strings and Markdown blocks cost `0` tokens on re-run via BLAKE3/SHA-256 content hashes | HIGH | CLI + `.lingo/` + `contracts/l10n/` |
| **Pre-Flight Token Quote & `--max-tokens` Budget Guard** | `--dry-run` reports exact delta key/block counts and estimated token spend before calling any LLM | LOW | `vox l10n sync` |
| **Starlight Native Multi-Locale Chrome + Tier-A Docs (`voxlang.org`)** | Localizes Starlight UI chrome and ~25–30 curated public onboarding/tutorial/journey/top how-to pages with clean English fallback for the rest | HIGH | `docs-astro/` + `docs/src/` |
| **Offline PR CI Gate (`vox ci l10n-check`)** | `$0` check enforcing missing keys, lockfile staleness, placeholder parity, and DNT compliance | LOW | `vox ci` |

### Differentiators (High Leverage)

| Feature | Value | Complexity |
|---|---|---|
| **One Shared Catalog SSOT for JS + Rust + Astro UI** | `contracts/l10n/messages/{namespace}/{locale}.json` eliminates split-brain translations between Axis GUI, CLI, and docs chrome | MEDIUM |
| **Markdown Block-Level Hash Lockfile** | Editing 1 paragraph in a 200-line tutorial re-translates only that paragraph (~200 tokens instead of re-translating the entire page) | MEDIUM |
| **Direct LLM-as-Critic Linguistic Audit (Phase 695)** | Evaluates real translated CLI diagnostics, Axis labels, and docs excerpts per locale for technical accuracy, terminology consistency, and idiomatic tone beyond HTTP 200 / non-empty checks | MEDIUM |
| **Local `$0` Translation Option (`oMLX` / `Qwen3.5`)** | Routing `vox l10n sync` through `vox_actor_runtime::llm` allows zero-API-spend local translation runs on Apple Silicon | LOW |

### Explicit Out of Scope / Anti-Features for `v12.2`

Do **NOT** translate or add these in `v12.2`:

- **`docs/src/archive/`** (`298` files) — historical archive, strictly excluded by repo policy.
- **`docs/src/architecture/`** (`505` files), **`docs/src/adr/`** (`49` files), **`docs/src/contributors/`** (`24` files), **`docs/src/ci/`** (`23` files), **`docs/src/api/`** (`124` files) — internal/generated/reference docs stay English.
- **`llms.txt` / `llms-full.txt`** — LLM indexing surfaces stay English for token efficiency and canonical syntax fidelity.
- **`.vox` source code blocks & language keywords** — grammar stays invariant across all locales.
- **`capabilityIndex.generated.ts` raw schemas** (`1.04 MB`) — keep schemas English; localize UI group/surface titles only.
- **MCP tool names & schemas (`vox_*`), CLI subcommands/flags, error codes (`E0xxx`), `--json`, `--for-llm`, `CI=true`** — machine-facing outputs stay strictly English.
- **Arabic (`ar`) RTL & Tier-2 locales** (`zh-Hant`, `hi`, `ru`, `vi`, `id`, `tr`) — deferred to a future milestone (RTL requires logical-CSS audit across 484 TSX files).
- **`vox.education` repo** — separate repository (TanStack Start + React 19); best handled as a separate repo milestone reusing the same Paraglide JS 2.0 + lockfile pattern.
