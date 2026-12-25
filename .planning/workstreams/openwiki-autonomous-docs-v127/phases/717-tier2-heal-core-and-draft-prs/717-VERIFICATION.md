---
phase: 717-tier2-heal-core-and-draft-prs
status: passed
verified: 2026-12-25
requirements: [HEAL-01, HEAL-02, HEAL-03, HEAL-04]
---

# Phase 717 Verification

All automated checks passed in `/Users/brbrainerd/dev/vox-wt-openwiki-v127`:
- `vox-doc-pipeline`: `201/201` tests (pre-remediation) + `8` `llm_verifier` + `15` `openwiki_heal` post-remediation; `clippy --tests -- -D warnings` exit `0`.
- `vox-db`: `kb_heal_proposals` `2/2` passed.
- `vox-search`: `promotion` `11/11` passed.
- `vox-orchestrator-mcp`: `openwiki_llm` + `repo_catalog_tools` `10/10` passed.
- `vox-cli-research`: `audit_claim_judge` + `audit::` `25/25` passed.
- `vox-cli`: `wiki_sync_auto_apply` `1/1`, `v91_self_healing_openwiki_e2e_proof` `1/1`, `ci_workflow_contract` `35/35`.
- `vox ci secret-env-guard`: `OK`.
- `vox-arch-check`: exit `0` (`0` errors; `0` new crate deps; `0` `layers.toml` edits).
- `contracts/reports/docs-freshness/bot-metrics.v1.json`: `accepted_prs: 0, rejected_prs: 0, open_draft_branches: {}`.
- `contracts/reports/docs-freshness/llm-verify-cache.v1.json`: `448` entries, `7` real `drifted`, `0` self-citations.
