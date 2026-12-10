---
phase: 539-vox-corpus-truth-sweep-and-wiki-bootstrap
workstream: openwiki-self-healing-docs-ssot-v91
status: completed
completed_at: "2026-12-09T21:48:00Z"
---

# Phase 539 Summary: Vox `docs/src/` (`voxlang.org`) Truth Sweep, Living Docs Enrichment & Superseded Doc Remediation

## What Changed

- **`crates/vox-doc-pipeline/src/claims/extractor.rs`:**
  - Refined `is_descriptive_context` and `is_skill_metadata_key` so explicit negative prohibitions (`"Do not create or edit ..."`, `"never create"`, `"was deleted"`, `"retired"`, `"prohibited"`, `"banned"`) and `SKILL.md` frontmatter `vox-*` metadata key examples (`vox-id`, `vox-category`, `vox-tools`, `vox-permissions`, `vox-version`, `vox-shell`, `vox-structured-output`) classify as `MentionRole::Mentions` rather than false-positive `Prescribes` deficits, while positive prescriptions stay `MentionRole::Prescribes`.
- **Flagship Tutorials & Explanations (`docs/src/tutorials/tut-knowledgebase-and-openwiki.mdx`, `docs/src/explanation/expl-architecture.md`, `docs/src/explanation/expl-compiler-lowering.md`):**
  - Updated `tut-knowledgebase-and-openwiki.mdx` to document in-place living OpenWiki pages inside `docs/src/` (`voxlang.org`) on Vox (with zero separate `docs/wiki/` folder) and aligned Tier-2 self-healing CLI flags and `Scan & Propose Heals` workflow.
  - Remediated `expl-architecture.md` and `expl-compiler-lowering.md` to reference shipped crates (`vox-ast`, `vox-codegen`, `vox-codegen-ts`, `vox-rn-codegen`, Candle + `qlora-rs` in `vox-populi`), contiguous lowering stages `1–6`, and zero retired Burn `model_final.bin` or phantom crate claims.
- **Reference Documentation (`docs/src/reference/{cli.md,mens-training.md,oratio-speech.md,populi.md}`):**
  - Removed retired CLI/internal references in `cli.md` in favor of canonical `contracts/cli/command-registry.yaml` commands.
  - Removed deleted Burn 0.19 / `wgpu` / `burn_hf_load.rs` / `vox-schola serve` / `check_cuda_feature_builds.sh` active-lane claims from `mens-training.md` and updated `--lora-exclude-lm-head` to reflect shipped Candle `qlora-rs` support.
  - Replaced retired `vox-oratio` / `vox-tools` / `crates/vox-orchestrator/src/mcp_tools/populi_startup.rs` references in `oratio-speech.md` and `populi.md` with `vox-speech`, `vox-orchestrator-mcp`, `crates/vox-ml-cli/src/commands/oratio_cmd.rs`, `crates/vox-orchestrator-mcp/src/oratio_tools.rs`, and `crates/vox-orchestrator-mcp/src/populi_startup.rs`.
- **Superseded ADR Frontmatter Triage (`docs/src/adr/{001-burn-backend-selection.md,004-codex-arca-turso-ssot.md,006-mens-full-graph-qlora-qlora-rs.md,007-qlora-rs-multi-layer-training-api.md,015-vox-docker-oci-portability-ssot.md}`):**
  - Added explicit `status: "legacy"`, `superseded_by: "..."`, and `training_eligible: false` metadata without rewriting historical decision prose, and verified `docs/src/adr/index.md` link integrity.

## Verification Highlights

- `cargo test -p vox-doc-pipeline --lib`: `177 passed; 0 failed` (including `negative_prohibitions_and_skill_metadata_downgrade_to_mentions` and `committed_docs_diagram_fences_are_valid`).
- `./target/debug/vox-doc-pipeline --lint-only`: `vox-doc-pipeline lint complete — no hard errors.` (`exit 0`).
- `test ! -d docs/wiki`: `exit 0` (zero `docs/wiki/` directory created on Vox; living generated subsystem/API pages reside in-place under `docs/src/architecture/subsystems/*.generated.md` and `docs/src/api/*.generated.md`).
