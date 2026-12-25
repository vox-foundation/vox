# Phase 695 Code Review (`v12.2` Unified Localization Engine)

**Scope:** 15 Milestone `v12.2` source files across `vox-foundation`, `vox-cli`, `vox-gui`, and `docs-astro` (reviewed read-only by `code-reviewer` subagent `1686e4d2-cc2f-45e8-9cf9-1a55ca67bb1d`).
**Security Clean:** Zero command-injection findings, zero secret leaks, zero LLM-boundary violations (`vox_actor_runtime::llm::llm_chat` only), and clean English-invariant locks in `vox-foundation::l10n::resolve_locale`.

## Severity Summary
- **Critical (4 — all fixed):**
  1. `commands/l10n.rs` — incremental `docs` sync clobbering fresh translated blocks with English → **Fixed:** loads existing `dest` file and merges existing translatable blocks into `block_map` before `reassemble_markdown`.
  2. `commands/l10n.rs` — rewriting untouched catalog JSON files and deleting `$`-prefixed metadata keys → **Fixed:** `load_raw_json` preserves `$` keys + `dirty_catalogs: BTreeSet<(String, String)>` restricts writes to mutated catalogs only.
  3. `l10n_engine/types.rs`, `check.rs`, `commands/l10n.rs` — path traversal, `./` prefix, backslash, and symlink escape in `docs-tier-a.v1.yaml` → **Fixed:** shared `validate_tier_a_page` rejects backslashes/non-`Component::Normal` segments/forbidden prefixes/`docs/src/` and checks `canonicalize()` containment (allows valid `a..b.md`). Unit test added.
  4. `l10n_engine/markdown_blocks.rs` — YAML frontmatter escaping/indentation/block-scalar corruption → **Fixed:** `yaml_double_quote` escapes `\n`, `\r`, `\t`, and control chars; proper escape decoding in `clean_frontmatter_value`; matches only column-0 `title:`/`description:` and skips block scalars (`|`, `>`, `|-`, `>-`, `|+`, `>+`). Unit test added.
- **Warning (15 — high-impact items fixed):**
  - **#5 Fixed** (`commands/l10n.rs`): `rsplit_once("::")` instead of `split("::b").next()`.
  - **#6 Fixed** (`commands/l10n.rs`): structured JSON output when `combined.items.is_empty() && json`.
  - **#7 Fixed** (`markdown_blocks.rs`): exact opening fence char and length `>= 3` (handles 4-backtick fences containing inner 3-backtick blocks). Unit test added.
  - **#10 Fixed** (`validator.rs`): iterates `text.chars()`, skips `{`/`}` inside inline backticks, whitespace-insensitive `other` branch check. Unit test added.
  - **#11 Fixed** (`validator.rs`): CJK/fullwidth punctuation boundary support in `extract_cli_flags`. Unit test added.
  - **#12 Fixed** (`validator.rs`): rejects empty translations for non-empty source + longest-first DNT matching on target (catches dropped `Vox` when `VoxAxis` is present). Unit test added.
  - **#13 Fixed** (`hash.rs`, `check.rs`, `delta.rs`, `commands/l10n.rs`): CRLF-normalized `compute_target_hash`.
  - **#14 Fixed** (`vox-foundation/src/l10n/format.rs`): single-pass placeholder interpolation (prevents double-interpolation). Unit test added.
  - **#15 Fixed** (`vox-foundation/src/l10n/resolve.rs`, `l10n_engine/types.rs`): excludes `zh-Hant`/`zh-TW`/`zh-HK`/`zh-MO` from downgrading to `zh-Hans`, and honors POSIX `LC_ALL=C`/`POSIX` precedence. Unit tests added.
  - **#16 Fixed** (`commands/l10n.rs`): `fm_fresh` checks extracted `clean_frontmatter_value` hash and raw trimmed hash against lockfile `target_hash` (keeps compatibility with existing stamped entries).
  - **#18 Partially Fixed** (`delta.rs`): bounds `JoinSet` in-flight tasks to `permits` (`concurrency.clamp(1, 64)`) and breaks immediately on `cancelled` errors (no wasted retries).
  - **#19 Partially Fixed** (`delta.rs`, `commands/l10n.rs`): deduplicates `target_locales` in `build_catalog_delta`; uses first target locale's system prompt (with `locale_term_pins`) for catalog token estimation.
  - **Deferred (non-blocking follow-ups):** #8 full multi-line MDX state machine, #9 general pathdiff helper for sibling `docs/src/` imports, #12 `preserve_patterns` regex enforcement, #17 `assistant` turn in retry history + list indentation preservation, #18 advisory lockfile + periodic mid-run checkpointing + dynamic `max_tokens` + retry backoff/budget factor, #19 `docs` in `run_status` & `docs/i18n/` validation in `check.rs`.
- **Info (9 — deferred):** #20–#28 (`catalog.rs` `lookup` stub & JSON error handling, double backticks, validator allocations, positional block IDs, `JoinError` metadata, `surfaceLabels.ts`/`vuvLabels.ts` typing/trim, `sidebar.mjs` locale list/ENOENT/subgroups, `env_truthy`).

## Verification Status
- `rustfmt --edition 2024` on all 9 edited `.rs` files → **exit 0**.
- `VOX_BROKER_RUN_TIMEOUT_SECS=900 cargo test -p vox-foundation --lib l10n` → **7/7 passed** (0.00s).
- `VOX_BROKER_RUN_TIMEOUT_SECS=900 cargo test -p vox-cli --lib l10n` → **0 errors/warnings in any `l10n` file**; blocked from running test binary by 3 unrelated errors in another session's file (`crates/vox-cli/src/commands/diagnostics/doctor/checks_standard/cli_gui_parity.rs:10,22,62` — `no associated function named optional found for struct DoctorCheck`).
- `VOX_SKIP_FRESHNESS_CHECK=1 ./target/debug/vox ci l10n-check` (previous binary) → **OK (48 files, 945 entries)**.
