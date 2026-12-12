# Phase 663: Attempt Ledger, Training Preflight & Spoke Scorecard - Context

**Gathered:** 2026-12-11
**Status:** Ready for planning
**Mode:** `--auto` (recommended defaults chosen; each logged below)

<domain>
## Phase Boundary

Record every completed training attempt per spoke cell (spoke x size) with its receipt and one diagnosis class. Cap at 3, refuse repeats that leave the diagnosed cause unchanged, and refuse anything after a capacity-limit diagnosis. Make training preflight mark capped runs incomplete and report truncation and LoRA-scale evidence. Seed the harness cells from the Phase 662 re-gate. Replace the hard-coded `INITIAL_LADDER` in Axis with a scorecard derived from the ledger and receipts.

Out of scope: retraining any harness cell (D-3), new spokes, prediction features.
</domain>

<decisions>
## Implementation Decisions

- **D-663-1 Ledger storage.** One tracked JSON file per cell: `contracts/mens/attempt-ledger/<spoke>/<size>.v1.json`, plus a schema `contracts/mens/attempt-ledger.v1.schema.json`. Same tracked-in-`contracts/` rule as frozen baselines (D-2). Append-only: a new attempt adds an entry, nothing is rewritten. `[auto]` recommended default. **Reversibility:** costly once receipts reference it.
- **D-663-2 Where the code lives.** Pure ledger logic (types, cap rules, cause-change check) goes in `vox-populi::mens` next to `frozen_baselines`/`gate_policy`. CLI `vox mens attempt record|status` goes in `vox-ml-cli/src/commands/mens/`. No new crate and no new crate edge.
- **D-663-3 What an attempt is.** An entry has `kind`: `trained` (counts), `regate` (logged, not counted, D-1), `capped` (logged, not counted, D-1), `incomplete` (logged, not counted). Only `trained` entries with a non-capped, finished run increment n/3.
- **D-663-4 Diagnosis classes.** Exactly four: `gate_bookkeeping`, `data`, `hyperparameters`, `capacity_limit`. Each diagnosis stores a `cause_fields` list naming the manifest fields it blames (for example `lora_alpha`, `seq_len`, `steps`, `train_data_sha256`). A new attempt must change at least one blamed field in its manifest versus the previous attempt, or it is refused. Evidence per class is documented in research; `capacity_limit` needs explicit written evidence and ends the cell.
- **D-663-5 Cause-change check.** Compare the attempt's manifest fields (from adapter card plus training manifest: `lora_rank`, `lora_alpha`, `seed`-excluded, `corpus_hash`, `train_data_sha256`, steps, seq_len, `base_revision`) against the previous attempt's, restricted to the blamed `cause_fields`. A changed seed alone never counts as a change.
- **D-663-6 Preflight integration.** Extend the training preflight (not the existing data-sufficiency `preflight.rs` semantics) with: capped-run detection (reads `train_complete` telemetry `capped`), over-length and truncation counts, and LoRA alpha/rank scale compared against sibling sizes of the same spoke. Output extends `contracts/mens/training-preflight.schema.json` additively (`additionalProperties` is already open). Add a truncation counter to `training_skip_stats.json` in both candle plugins (cuda and metal share `finalize.rs` shape); bump its schema string.
- **D-663-7 Seeding (LEDG-05).** Seed harness cells from the five `contracts/reports/mens/v99-regate/<label>/adapter_card.json` files and their receipts. Adapter cards carry `lora_rank`, `lora_alpha`, `corpus_hash`, `train_data_sha256`, manifest digest. They do NOT carry steps or seq_len, and the run directories are not in this worktree. So the 27B diagnosis records alpha 8 vs 16 at the other sizes as verified evidence and records steps and seq_len as `unverified (run dir not recovered)`. The 4B seq 1536 vs 1024 comparison is recorded only if the training manifest can be found; otherwise it is recorded as unverified. Never invent values.
- **D-663-8 Seeded attempt counts.** Each seeded v99 harness adapter is one `trained` attempt (n=1/3) with its re-gate verdict from Phase 662. 27B is diagnosed `hyperparameters` (alpha) with `steps`/`seq_len` unverified; it is not retrained here (D-3).
- **D-663-9 Scorecard source (LEDG-06).** Axis reads a new Tauri command returning rows `{spoke, size, verdict, attempts, diagnosis, gate_flag}` built from the ledger plus Phase 662 `gate_status` rows. Cells with no ledger entry and no receipt show `not trained`, never a green state. `INITIAL_LADDER` fake states (`gated`, `afk_running`, `queued`) are removed; the ladder keeps only sizes/metadata. Reuse the Phase 662 `GateBadge` for verdicts.
- **D-663-10 Naming.** Do not reuse `mens-spoke-scorecard.v1.json` (existing synthetic roundtrip scorecard). New names: `attempt-ledger` and `cell-scorecard`.
- **D-663-11 Tests.** Rust unit tests for cap, capacity-limit refusal, cause-unchanged refusal, D-1 non-counting, ledger schema round trip. Mutation proof for each refusal rule. Playwright stepper spec with screenshots under `crates/vox-gui/ui/e2e/` using the existing mock harness.

### Claude's Discretion
CLI flag spelling, JSON field ordering, scorecard column layout (follow `MensTrainingView` existing styling).
</decisions>

<canonical_refs>
## Canonical References

- `.planning/workstreams/axis-harness-spokes-autocomplete-v117/REQUIREMENTS.md` (LEDG-01..06, D-1, D-3)
- `crates/vox-populi/src/mens/{frozen_baselines,gate_policy,gate_flag}.rs`
- `crates/vox-ml-cli/src/commands/mens/{preflight.rs,eval_gate/gate_status.rs}`
- `crates/vox-plugin-mens-candle-{cuda,metal}/src/candle_qlora_train/finalize.rs`
- `contracts/mens/training-preflight.schema.json`, `contracts/reports/mens/v99-regate/*/adapter_card.json`
- `crates/vox-gui/ui/src/components/surfaces/Models/MensTrainingView.tsx` (`INITIAL_LADDER`)
</canonical_refs>

<code_context>
## Existing Code Insights

- `training_skip_stats.json` has `skip_curriculum`, `skip_short_seq` but no truncation counter.
- Adapter cards lack steps and seq_len; the 27B/4B run directories are absent from this worktree.
- The v99 harness cards: 4B alpha 16, 27B alpha 8, rank 16 at both, same corpus and data hash.
- Candle metal plugin may have its own `finalize.rs`; plan must check both plugins.
</code_context>

<specifics>
- 27B `agent_episodes` loss (Phase 662 verdict) is the evidence the seeded diagnosis cites.
</specifics>

<deferred>
## Deferred Ideas

- Retraining 27B or 4B (D-3, diagnose only).
- Enlarging `rust_bench` and re-gating rust adapters (carry-over; rust cells seed as `not trained under ledger`).
- Re-running v99 adapters under the training-format prompt layout (separate eval task).
</deferred>
