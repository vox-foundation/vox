---
phase: 539-vox-corpus-truth-sweep-and-wiki-bootstrap
workstream: openwiki-self-healing-docs-ssot-v91
milestone: v9.1
status: planned
---

# Phase 539 Context: Vox `docs/src/` (`voxlang.org`) Truth Sweep, Living Docs Enrichment & Superseded Doc Remediation

## Goal

Eliminate factual untruths across Vox's flagship tutorials, explanations, references, root agent guides, and architecture SSOTs (`CORPUS-01`), materialize AST-coupled living OpenWiki sections directly inside `docs/src/` (`voxlang.org`) with zero `docs/wiki/` directory (`CORPUS-02`), triage superseded ADRs and obsolete point-in-time planning/research documents (`CORPUS-03`), and re-index Vox's KB while tightening every freshness ratchet to `0` unsuppressed deficits across all `status: "current"` pages (`CORPUS-04`).

## Measured Deficit Distribution at `HEAD` (`corpus-ratchet.v1.json`)

- Total open findings in `metrics.v1.json`: `987` (`875` active ratcheted deficits in `corpus-ratchet.v1.json`, `0` in `baseline.v1.json`):
  - `docs/src/architecture/`: `591` (dominated by historical point-in-time specs/plans lacking `status: "research" | "roadmap" | "legacy"` or ready for `docs/src/archive/`, plus active SSOT stale references)
  - `docs/src/reference/`: `96` (`mens-training.md`, `mens-serving-ssot.md`, `cli.md`, `oratio-speech.md`, `codex-http-api.md`, `populi.md`, and siblings)
  - `docs/src/adr/`: `71` (un-statused historical ADRs `001`, `003`, `004`, `006`, `007`, `008`, `015`, `024`, `037` defaulting to `Prescribes` + minor stale paths in active ADRs)
  - `docs/src/how-to/`: `44`
  - `docs/src/contributors/`: `31`
  - `AGENTS.md` (`23`) + `README.md` (`11`): includes negative prohibition sentences (`Do not create docs/src/SUMMARY.md`), SKILL.md YAML metadata keys (`vox-id`, `vox-category`), and `SURFACE_REGISTRY` surface count (`32` -> `33`)
  - `docs/src/ci/` (`22`), `docs/src/operations/` (`13`), `docs/src/explanation/` (`13`), `docs/src/community/` (`2`)

## Architectural Decisions

- **D-01 — Honest prohibition & SKILL metadata role classification (`extractor.rs`):** Downgrade mentions on explicit negative-prohibition lines (`do not create`, `never create`, `retired`, `was replaced by`, `was deleted`) and `SKILL.md` frontmatter `vox-*` metadata key lists (`vox-id`, `vox-category`, `vox-tools`, `vox-permissions`) to `MentionRole::Mentions` in `extractor.rs` — never reintroducing deleted-crate aliases or `!target.contains("nonexistent")` cheats in `resolver.rs`.
- **D-02 — Directory-sharded parallel corpus remediation (`CORPUS-01`, `CORPUS-03`):** Partition Markdown remediation into 4 strictly disjoint directory lanes (`Lane A`: `tutorials/`, `explanation/`, `AGENTS.md`, `README.md`; `Lane B`: `reference/`, `how-to/`; `Lane C`: `adr/`, `contributors/`, `ci/`, `operations/`, `community/`; `Lane D`: `architecture/` + `archive/`) so 4 Neon agents execute concurrently with zero file overlap.
- **D-03 — Archival & ADR metadata compliance (`CORPUS-03`):** Mark superseded ADRs (`001`, `004`, `006`, `007`, `015`, `024`, `037`, and historical siblings) with `status: "legacy"` or `"deprecated"`, explicit `superseded_by`, and `training_eligible: false` (never rewriting historical ADR prose). Move genuinely obsolete point-in-time planning snapshots into `docs/src/archive/` with mandatory `status: "archived"`, `training_eligible: false`, and `archived_date: "2026-12-09"` (`check_archival_pipeline` contract), updating inbound links and `docs-astro/public/_redirects` where needed so `check-links` and `docs_orphan_pages` stay green.
- **D-04 — In-place `docs/src/` living OpenWiki materialization (`CORPUS-02`):** Materialize `docs/src/architecture/subsystems/*.generated.md`, `docs/src/api/*.generated.md`, and `docs/src/openwiki/**` (`<!-- openwiki:auto:start -->` / `<!-- vox:auto:start -->` blocks) directly inside `docs/src/` (`voxlang.org`), linking `docs/src/openwiki/README.md` from `docs/src/architecture/openwiki-self-healing-docs-ssot-2026.md` and verifying `! -d docs/wiki`.
- **D-05 — Live KB reindex & zero-deficit ratchet lock (`CORPUS-04`):** Execute live `vox kb reindex`, shrink `kb-facet-backlog.v1.yaml` via `ratchet_kb_facet_backlog` (never adding entries), regenerate `doc-inventory.json`, and tighten `baseline.v1.json` + `corpus-ratchet.v1.json` + `ledger.v1.json` + `docs-freshness/{findings,metrics}.v1.json` to `0` unsuppressed deficits across all `status: "current"` pages.

## Constraints & Invariants

- Never edit `*.generated.md` files by hand; regenerate them via their `vox ci` generators.
- Never add entries to `contracts/documentation/kb-facet-backlog.v1.yaml` or `contracts/reports/docs-freshness/suppressions.v1.json`; both only shrink.
- Never set `human_attested_by` in frontmatter as an agent, and keep `AGENTS.md` concise and compliant with `overlay_parity` (`contracts/documentation/overlay-claims.v1.yaml`).
