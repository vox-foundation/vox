---
phase: 580
workstream: mens-learner-compaction-v98
title: "Automatic Session-Log Learner"
completed_at: 2026-12-03
requirements:
  - LEARN-01
  - LEARN-02
  - LEARN-03
  - LEARN-04
---

# Phase 580 Summary: Automatic Session-Log Learner

## Delivered

- **Deterministic Episode Builder (`LEARN-01`):**
  - Implemented [`crates/vox-corpus/src/corpus/learner/episode_builder.rs`](../../../../crates/vox-corpus/src/corpus/learner/episode_builder.rs) (`build_episodes`) grouping raw `vox.trace_event.v1` events by `session_id`, sorting deterministically by `(seq, created_at_ms, id)`, reconstructing `EpisodeTurn`s with `TurnProvenance`, tool calls/results, interventions, turn-end status, and late-arriving `label` joins, and hashing canonical `xxh3_128` digests.

- **Versioned Labeling Policy (`LEARN-02`):**
  - Added [`contracts/mens/learner-labeling-policy.v1.yaml`](../../../../contracts/mens/learner-labeling-policy.v1.yaml) (registered as `mens-learner-labeling-policy-v1` in [`contracts/index.yaml`](../../../../contracts/index.yaml)) and pure policy engine [`crates/vox-corpus/src/corpus/learner/policy.rs`](../../../../crates/vox-corpus/src/corpus/learner/policy.rs) (`LearnerLabelingPolicy`, `derive_candidates`, `is_holdout_session`) converting unchanged episodes into SFT candidates, DPO pairs (Auto-DPO repairs + re-ask recovery), and whole-session hash-held-out eval items.

- **Fail-Closed Admission & Provenance (`LEARN-03`, `LEARN-04`):**
  - Implemented [`crates/vox-corpus/src/corpus/learner/admission.rs`](../../../../crates/vox-corpus/src/corpus/learner/admission.rs) enforcing secret/vendor filtering (`vox-redact` + vendor model regex), fail-closed `HeldoutFirewall` + `SalvageFirewall` (`load_fail_closed` exposed from `harness_union.rs`), canonical `vox_mcp_registry::registry_entry` tool catalog validation, GUI polling tool drops (`vox_pending_approvals`, `vox_feedback_list`, `vox_mesh_nodes`), eval-gate session drops, MENS external-oracle enforcement, content-digest deduplication, semantic-entropy diversity gating (`vox_eval::eval_semantic_entropy`), and Trusty snapshot sealing.
  - Added additive `source_event_ids` and `policy_version` fields plus `with_learner_provenance` on `TrainingRecordV2` in [`crates/vox-corpus/src/training/contract.rs`](../../../../crates/vox-corpus/src/training/contract.rs).

- **Third-Party Importers, `vox learner import|run` & Harness Integration (`LEARN-04`):**
  - Implemented [`crates/vox-corpus/src/corpus/learner/importer.rs`](../../../../crates/vox-corpus/src/corpus/learner/importer.rs) for Claude Code and Antigravity JSONL transcripts, retaining only user prompts, tool calls/results, and deterministic oracle outcome labels while stripping all vendor completions and thinking traces.
  - Added `load_all_trace_events` in [`crates/vox-db/src/store/ops_agents.rs`](../../../../crates/vox-db/src/store/ops_agents.rs) (no schema change), wired `learner_snapshot_paths` / `live_session_rows` into [`crates/vox-corpus/src/corpus/harness_union.rs`](../../../../crates/vox-corpus/src/corpus/harness_union.rs), added `vox learner import` & `vox learner run` (with CAS resolution and `persist_snapshot_to_db`) in [`crates/vox-cli/src/commands/learner.rs`](../../../../crates/vox-cli/src/commands/learner.rs), and synced CLI/operations/capability contracts & generated docs.
