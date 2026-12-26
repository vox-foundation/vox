---
phase: 720-corpus-reorg-demotion-and-ratchet
status: verified
requirements:
  - ORG-01
  - ORG-02
  - ORG-03
  - ORG-04
---

# Phase 720 Verification — Corpus Reorganization, Demotion & Ratchet Burn-Down

| Requirement | Status | Evidence |
|---|---|---|
| `ORG-01` | PASS | Dynamic `discover_duplicate_clusters` + `plan_verified_duplicate_consolidation` (`canon_doc` > `.generated.md` > `-ssot` > `current` > non-current > redirect stub; wildcard-aware cycle/chain checks; strict marker validation) emitted `5` idempotent `301` rules in `docs-astro/public/_redirects`; `setup-content.mjs` omits the 5 redirect-stub routes from Starlight's mirror (`setup-content.test.mjs` `5/5`). |
| `ORG-02` | PASS | `triage_corpus_lifecycle` scanned `505` `architecture/` + `49` `adr/` files, demoting unprotected historical docs to `status: "research"` (`page-status.mjs` & `page-status.test.mjs` untouched, `7/7`), protecting true SSOTs, `canonical-map.v1.yaml` `canon_doc`s, `layers.toml` paths + bare filenames, and `llms.txt` targets (`llms-verified` OK, `canonical-map-verify` OK, `037`/`adr-042`/`adr-043`/`cross-platform-guarantees-audit-and-enforcement-2026-06-15.md` kept `current`). |
| `ORG-03` | PASS | `corpus-ratchet.v1.json` burned down `775 -> 317` unique fingerprints (`0` duplicates; `README: 3 -> 0`, `adr: 47 -> 4`, `arch-other: 313 -> 82`, `dated: 252 -> 89`, `other: 160 -> 142`; `64` fixed + `394` demoted/excluded in `phase-720-ratchet-burndown.v1.json`), `baseline.v1.json` at `0`, `vox audit docs --check-drift` passed. |
| `ORG-04` | PASS | `VOX_DISABLE_AUTO_KB_REINDEX` registered in `CONFIG_KEYS` (`NodeLocal`, `gui: None`), worktree isolation via `.vox/worktree-setup.marker` + `gitdir:` `/worktrees/` check, `kb_tools::auto_refresh` single-slot `cap = 1` / `<= 300s` backoff / shutdown drain / `global_library_stamp`, `vox-orchestrator-d` skips poller on Memory DB fallback & stdio one-shot; `vox-config` `156/156`, `kb_tools::` `32/32`, `vox-orchestrator-d` `52/52`. |
