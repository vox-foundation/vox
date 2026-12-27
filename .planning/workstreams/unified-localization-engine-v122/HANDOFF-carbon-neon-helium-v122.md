# Execution Handoff — Carbon → Neon / Helium (`v12.2` Unified Localization Engine)

**Workstream:** `unified-localization-engine-v122`
**Milestone:** `v12.2` (`Phases 690–695`, `11` plans, `22` requirements)
**Planned in:** Gemini Carbon (Low)
**Execute in:** Gemini Helium (mechanical contracts/wiring/rollout) & Gemini Neon (logic/TDD/UI/docs integration), escalating back to Gemini Carbon on 2-strike stops or Phase 695 linguistic critique.

## Wave DAG & Model Assignments

| Wave | Plan | Parallelism | Model | Requirements | Focus |
|---|---|---|---|---|---|
| 1 | `690-01-PLAN.md` | Sequential root | **Helium** | `CORE-01..03` | `contracts/l10n/` SSOT + `vox_crypto` BLAKE3 hash module |
| 2 | `690-02-PLAN.md` | Parallel with 691-01, 692-01 | **Neon** | `CORE-04..05` | Parity validator + offline `$0` `vox ci l10n-check` |
| 2 | `691-01-PLAN.md` | Parallel with 690-02, 692-01 | **Neon** | `AXIS-01,02,04` | Paraglide JS 2.0 CLI + `.lingo/config.json` + `<LocaleSwitcher />` + CJK CSS |
| 2 | `692-01-PLAN.md` | Parallel with 690-02, 691-01 | **Neon** | `CLI-01..02` | `vox_foundation::l10n` (`catalog`, `format`, English-locked `resolve`) |
| 3 | `691-02-PLAN.md` | Parallel with 692-02, 693-01, 694-01 | **Helium + Neon** | `AXIS-03,05` | Axis shell chrome + `surfaceLabels.ts` + 7 VUV `.vox` decks |
| 3 | `692-02-PLAN.md` | Parallel with 691-02, 693-01, 694-01 | **Helium** | `CLI-03` | Wire `vox_foundation::l10n` into `vox-cli`, `vox-compiler`, `vox-lsp` |
| 3 | `693-01-PLAN.md` | Parallel with 691-02, 692-02, 694-01 *(wait if `690-02` still editing `catalog.v1.yaml`)* | **Neon** | `CLI-04, VER-01` | Delta planner, `--dry-run`, `--max-tokens`, `vox l10n sync` (`vox_actor_runtime::llm::llm_chat`) |
| 3 | `694-01-PLAN.md` | Parallel with 691-02, 692-02, 693-01 | **Helium + Neon** | `DOCS-01,02,04` | `docs-tier-a.v1.yaml`, `docs/i18n` walker exemptions, Starlight `locales:`, `remark-doc-links` |
| 4 | `694-02-PLAN.md` | Sequential | **Neon** | `DOCS-03` | Block-level Markdown/MDX chunker + `--surface docs` sync |
| 5 | `695-01-PLAN.md` | Sequential | **Helium** | `VER-02` | Full 7-locale sync, `0`-delta idempotence, build & cross-repo parity gates |
| 6 | `695-02-PLAN.md` | Parallel T1 → Carbon T2 | **Neon + Carbon** | `VER-03..04` | Playwright multi-locale overflow audit + Carbon LLM-as-Critic review |

> **Shared-file safety rule:** Never dispatch two parallel subagents that edit the same file (`crates/vox-cli/src/l10n_engine/mod.rs` and `contracts/operations/catalog.v1.yaml` / `contracts/cli/command-registry.yaml` / `command_catalog_paths_baseline.txt` serialize across Wave 1 → 2 → 3 → 4). Within Wave 2, `690-02` edits `vox-cli`/`vox-cli-ci`, `691-01` edits `vox-gui/ui`, and `692-01` edits `vox-foundation` — 100% file-disjoint. Within Wave 3, `693-01` and `694-01` touch disjoint files except `694-01` only touches `ci/run_body_helpers/docs.rs`.

## Executor Rules (Mandatory for Neon & Helium)

1. **Verify-before-use:** Run every `<read_first>` and `rg` check before editing. Never assume an API or symbol name.
2. **Atomic green state:** Every task ends compiling and passing its scoped test command (`timeout 900s cargo nextest run -p <crate> <filter>` or `timeout 300s pnpm --dir ...`).
3. **Formatting:** Run `rustfmt --edition 2024 <changed .rs files>` — NEVER `cargo fmt --all`.
4. **No new crate deps / no `crate-edges` edits:** `vox_foundation::l10n` avoids all new crate edges; `vox_crypto` avoids direct `blake3`/`sha2` imports.
5. **No paid network egress in unit tests:** Always use mock `TranslationBackend` in `l10n_engine` unit tests.
6. **Two-strike circuit breaker:** If a verification command fails twice with the same error, or a task needs a file/dep outside its `<files>` block, **STOP** and escalate back to Gemini Carbon with the raw log tail.
7. **Git hygiene:** Batch commits cleanly per completed plan; never touch unrelated dirty files or other workstreams (`workspace-context-spokes-v121`).
