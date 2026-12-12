# Phase 663: Attempt Ledger, Training Preflight & Spoke Scorecard - Research

**Researched:** 2026-12-11
**Domain:** Rust (vox-populi `mens`, vox-ml-cli, two Candle plugins, vox-gui Tauri) + React/Playwright (Axis `mens` view)
**Confidence:** HIGH on code structure and run-dir evidence (files opened this session); MEDIUM on diagnosis-rule design (a proposal, flagged below)

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions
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

### Deferred Ideas (OUT OF SCOPE)
- Retraining 27B or 4B (D-3, diagnose only).
- Enlarging `rust_bench` and re-gating rust adapters (carry-over; rust cells seed as `not trained under ledger`).
- Re-running v99 adapters under the training-format prompt layout (separate eval task).
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description | Research Support |
|----|-------------|------------------|
| LEDG-01 | `vox mens attempt record\|status` per spoke cell with receipt + one diagnosis class | Sections 1, 4, Code Examples (types), CLI registration checklist in Pitfall 9 |
| LEDG-02 | Refuse 4th attempt, any attempt after capacity-limit, and attempts that leave the diagnosed cause unchanged | Section 1 (rules), Architecture Pattern 2 (pure `check_new_attempt`) |
| LEDG-03 | Re-gate / capped / incomplete logged, not counted (D-1) | Section 2 (capped source of truth), **Finding 1 (4 of 5 seeded runs are capped)** |
| LEDG-04 | Preflight marks capped incomplete; reports over-length/truncation and LoRA scale vs siblings | Sections 2 and 3, **Finding 3 (rsLoRA changes what "scale" means)** |
| LEDG-05 | Seed harness cells from GATE-08 incl. 27B diagnosis and 4B 1536 vs 1024 | Section 5 (run dirs ARE recoverable from `/Users/brbrainerd/dev/vox/mens/runs`) |
| LEDG-06 | Axis scorecard from ledger + receipts, Playwright stepper | Section 6 |
</phase_requirements>

## Summary

Three facts change the plan relative to CONTEXT.md. First, the run directories CONTEXT says are "not recovered" **do exist** read-only in the main checkout at `/Users/brbrainerd/dev/vox/mens/runs/v99-harness-v2-{0_8b,2b,4b,9b,27b}/` with `training_manifest.json`, `train-record.json`, `run_summary.json`, `training_skip_stats.json` and `telemetry.jsonl`. Steps, seq_len, lr, epochs, cap and capped status are recoverable for all five. Second, those files show **4 of the 5 seeded v99 harness runs were `capped`** (0.8B, 4B, 9B, 27B; only 2B finished). Under D-1 and D-663-3 a capped run is logged but not counted, which directly contradicts D-663-8 ("each seeded adapter is one `trained` attempt, n=1/3"). The 27B adapter that FAILED the gate was trained for 44 optimizer steps and completed 1 of 2 epochs. This needs a decision before planning (Open Question 1). Third, the 27B `alpha 8` is not a lower LoRA scale: that run passed `--use-rslora` (the others did not), and the repo's rsLoRA definition makes its effective scale 2.0 against 1.0 at the siblings. A preflight that compares raw `alpha` alone would mislabel it.

The `skip_curriculum` jump (0 in earlier work, 222 at seq 1536, 239 at seq 1024) is **not caused by seq_len**. The curriculum counter only increments when `config.curriculum` is true (`encoding.rs:97`), the v99 runs used git `07a7005b0` where the harness profile inherited `defaults.curriculum: true` (the `curriculum: false` override landed later in `da8c04dbc`, not an ancestor), and the 222 to 239 step coincides with a different training file (`train_data_sha256` `9d9bf14c...` at 0.8B/2B vs `461cf6c2...` at 4B/9B/27B; planned steps 2230 vs 2548 at 2 epochs). Truncation is not counted anywhere today: over-length rows are truncated, not skipped, inside `fit_to_seq_len`.

The code layout supports the locked decisions with no new crate edge: pure ledger types go beside `frozen_baselines`/`gate_flag` under feature `mens` in `vox-populi`; `vox-ml-cli` already depends on `vox-populi`; `vox-gui` reaches `vox-populi` only through `vox_orchestrator::catalog` re-exports (the Phase 662 pattern), so the scorecard reader is one more re-export. The Axis ladder is broken worse than "fake green": its rows are the legacy Qwen3 sizes (0.6B to 32B), its columns are eight legacy spoke ids that match no gate-status spoke, the backend `cells` it already receives are ignored, and five handlers write fabricated `gated` states.

**Primary recommendation:** Build `vox_populi::mens::attempt_ledger` (pure types + `check_new_attempt` + `cell_scorecard`) and a post-run `attempt_preflight` over the run directory; derive `kind` mechanically from `train-record.json` status and `adapter_sha256` (never from a CLI flag); resolve Open Question 1 before seeding; replace the matrix body with a new `CellScorecard.tsx` fed by one new Tauri command that re-uses `gate_flag`.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Ledger types, cap rules, cause-change check | Backend lib (`vox-populi::mens`) | - | Pure, shared by CLI and GUI; D-663-2 |
| `vox mens attempt record\|status` | CLI (`vox-ml-cli`) | - | File IO + printing only, like `gate-status` |
| Truncation counter, `capped` flag | Training plugins (cuda + metal) | `vox-plugin-mens-candle-core` (encode) | Counting site is inside each plugin's loop; encoding lives in core |
| Post-run attempt preflight (capped, truncation, scale vs siblings) | Backend lib | CLI (invokes it from `attempt record`) | Needs finished run files; the existing `training-preflight.json` is written BEFORE training |
| Scorecard rows | Backend lib (`cell_scorecard`) | Tauri command in `vox-gui` | One reader; GUI must not call vox-ml-cli |
| Scorecard rendering | Browser (React `CellScorecard.tsx`) | `GateBadge` reuse | Display only; parse IPC at the boundary |
| Ledger persistence | Tracked JSON under `contracts/mens/attempt-ledger/` | - | D-663-1, reviewed in PRs |

## Standard Stack

### Core
| Library | Version | Purpose | Why Standard |
|---------|---------|---------|--------------|
| serde / serde_json (workspace) | workspace | Ledger types and JSON IO | Already used by `frozen_baselines.rs:6-7` [VERIFIED: crates/vox-populi/src/mens/frozen_baselines.rs:6-7] |
| `vox_bounded_fs::read_utf8_path_capped` | workspace | Capped file read | Used by `frozen_baselines.rs:46-49` [VERIFIED: same file] |
| `vox_crypto::facades` (`secure_hash`, `hex_encode`) | workspace | Digests (receipt hash, optional entry chain) | Required by the cryptography policy; `frozen_baselines.rs:51-53` uses it |
| `jsonschema` (workspace, already a vox-populi dependency) | workspace | Schema round-trip test | `crates/vox-populi/Cargo.toml:182` `jsonschema = { workspace = true, default-features = false }`; pattern at `crates/vox-populi/tests/training_preflight_schema_validation.rs:1-26` |
| clap (already in vox-ml-cli) | workspace | `attempt` subcommand args | `GateStatusArgs` pattern, `gate_status.rs:17-34` |

### Supporting
| Library | Version | Purpose | When to Use |
|---------|---------|---------|-------------|
| Playwright + `installTauriMock` + `addInvokeOverrides` | existing | Stepper spec | Copy `e2e/mens-gate-badge.spec.ts` |
| vitest + testing-library | existing | `CellScorecard` unit test, `parseCellScorecard` | Mirrors `GateBadge.test.tsx` |

**Installation:** none. No new package is added to any manifest.

## Package Legitimacy Audit

No external packages are installed by this phase (all libraries above already resolve in the workspace). Audit: **not applicable**. Packages removed [SLOP]: none. Packages flagged [SUS]: none.

## Architecture Patterns

### System Architecture Diagram

```
 training run dir (mens/runs/<run>/)                      tracked, reviewed in PR
 ┌────────────────────────────────────┐                  ┌──────────────────────────────────────────┐
 │ train-record.json  status          │                  │ contracts/mens/attempt-ledger/           │
 │ run_summary.json   capped          │   vox mens       │   <spoke>/<size>.v1.json (append-only)   │
 │ training_manifest  rank/alpha/...  │   attempt record │   entries[]: kind, receipt ref, manifest │
 │ training_skip_stats truncation(v2) │ ───────────────► │   snapshot, diagnosis{class,cause_fields}│
 │ adapter_card.json  adapter_sha256  │   (1) post-run   └───────────────▲──────────────────────────┘
 │ gate_receipt.<spoke>.json          │       preflight                  │ load/validate
 └────────────────────────────────────┘   (2) derive kind                │
                                          (3) check_new_attempt          │
                                          (4) append                     │
                                                                         │
 gate_policy::spoke_gate_rows / gate_flag(run_dir, root) ──┐             │
                                                           ▼             │
                                  vox_populi::mens::attempt_ledger::cell_scorecard(root)
                                                           │
              ┌────────────────────────────┬───────────────┴──────────────┐
              ▼                            ▼                              ▼
   `vox mens attempt status`   vox_orchestrator::catalog re-export   (tests)
        (CLI table)            └─► vox-gui Tauri `mens_cell_scorecard`
                                        └─► CellScorecard.tsx (+ GateBadge)
```

### Recommended Project Structure
```
crates/vox-populi/src/mens/
├── attempt_ledger.rs          # types, check_new_attempt, kind derivation, cell_scorecard (<500 non-blank lines)
├── attempt_ledger_tests.rs    # sibling test file (pattern: gate_flag_tests.rs)
├── attempt_preflight.rs       # post-run capped / truncation / scale-vs-siblings (pure over run dir + ledger)
contracts/mens/
├── attempt-ledger.v1.schema.json
└── attempt-ledger/<spoke>/<size>.v1.json
crates/vox-ml-cli/src/commands/mens/attempt.rs   # record|status (sibling of preflight.rs, status.rs)
crates/vox-gui/src/commands/mens_cell_scorecard.rs
crates/vox-gui/ui/src/components/surfaces/Models/CellScorecard.tsx (+ .test.tsx)
crates/vox-gui/ui/e2e/mens-cell-scorecard.spec.ts
scripts/mens/seed-attempt-ledger.vox              # seeding is project glue: .vox only, not .sh/.py
```

### Pattern 1: Mirror `frozen_baselines` / `gate_flag`
Module declared under `#[cfg(feature = "mens")]` in `crates/vox-populi/src/mens/mod.rs` next to the existing `gate_policy` (line 30-31), `frozen_baselines` (33-34) and `gate_flag` (36-37) declarations [VERIFIED: crates/vox-populi/src/mens/mod.rs:30-37, quoted: `#[cfg(feature = "mens")]\npub mod gate_policy;` ... `pub mod gate_flag;`]. Data structs use `#[derive(Debug, Clone, Serialize, Deserialize)]` and `#[serde(deny_unknown_fields)]`, with a `pub const INDEX_REL`/`INDEX_SCHEMA` pair and a `load_index(root)` that rejects a wrong `schema` string [VERIFIED: frozen_baselines.rs:10-20, 67-77, quoted `pub const INDEX_SCHEMA: &str = "vox_mens_frozen_baselines_v1";`]. Tests live in a sibling `*_tests.rs` via `#[cfg(test)] #[path = "gate_flag_tests.rs"] mod tests;` [VERIFIED: gate_flag.rs:178-180].

### Pattern 2: Pure refusal function, kind derived not asserted
```rust
// Source: proposed; shape follows gate_flag.rs (pure over files, returns a typed result).
pub enum Refusal { CellEnded, FourthAttempt, CauseUnchanged { blamed: Vec<String> }, NotCounted(Kind) }
pub fn check_new_attempt(ledger: &CellLedger, cand: &Candidate) -> Result<(), Refusal>;
```
`Candidate.kind` is computed by `derive_kind(run_dir, ledger)`: `capped` if `train-record.json` `status` is `capped` (else `run_summary.json` `capped == true`, else the LAST `train_complete` whose `run_id` equals the summary's); `regate` if `adapter_card.adapter_sha256` already appears in the ledger; `incomplete` if `status` is `not_trained`; else `trained`. The CLI takes no `--kind`.

### Anti-Patterns to Avoid
- **Accepting `--kind trained` from the operator.** A capped run can then be laundered into a counted attempt; derive it from the run's own files.
- **Storing run-directory paths or manifest absolute paths in the tracked ledger.** `training_manifest.json` contains `"/Users/brbrainerd/..."` in `train_file` and `tokenizer_path` [VERIFIED: 27B training_manifest.json]; 662-08 enforces a no-home-paths test. Snapshot only the field whitelist.
- **Referencing the run dir instead of snapshotting.** `training_manifest.json` is overwritten when a run reuses a directory (the 4B dir holds two runs, Section 5).
- **Copying the receipt verdict into the scorecard.** Recompute with `gate_flag` so a stale receipt reads `needs_re_gate` (Phase 662 rule).

## Don't Hand-Roll

| Problem | Don't Build | Use Instead | Why |
|---------|-------------|-------------|-----|
| Gate verdict / staleness for a cell | A second verdict reader | `vox_populi::mens::gate_flag::gate_flag(run_dir, Some(root))` | One reader is a Phase 662 invariant (`gate_flag.rs:1-5`) |
| Spoke and size of a run | Parsing directory names | `adapter_card.json` `spokes` + `gate_policy::run_base_pin` + `frozen_baselines::entry_for_pin(..).size` | Same code `gate_status.rs:109-112` uses; the dir name is never read (`gate_policy.rs:70-72`) |
| Digests | direct `blake3`/`sha2` | `vox_crypto::facades::{secure_hash,hex_encode}` | Crypto policy; `frozen_baselines.rs:51-53` |
| Verdict badge | New badge | `GateBadge` + `parseGateFlag` | D-663-9; `GateBadge.tsx` |
| Schema validation in tests | Hand-written checks | `jsonschema::Validator` | Pattern at `training_preflight_schema_validation.rs` |
| Binomial/McNemar stats | anything | not needed here; read from receipts | Phase 662 owns it |

**Key insight:** Phase 663 adds bookkeeping over existing evidence. Every new number comes from a file a run or the gate already wrote.

## Findings by Research Question

### 1. Diagnosis-class rules and the fields available for the cause-change check

**Fields that exist today** (opened this session):

| Source file | Fields (verbatim keys) |
|-------------|------------------------|
| `adapter_card.json` (25 keys) [VERIFIED: jq keys on contracts/reports/mens/v99-regate/qwen35_0_8b/adapter_card.json] | `adapter_sha256, backend, base_hf_id, base_revision, base_rung, corpus_hash, cost_usd, created, data_slice_histogram, git_sha, lora_alpha, lora_rank, metrics, preset_version, provenance_attribution_required, provider, quantization, seed, spoke, spokes, syntax_fingerprint_kind, train_data_sha256, train_lanes, training_manifest_digest, training_syntax_fingerprint`. `metrics` is `null` in all five. No steps, seq_len, lr, epochs. |
| `training_manifest.json` (not in the worktree; main checkout) [VERIFIED: 27B file] | `rank, alpha, seq_len, epochs, seed, grad_accum, train_file (absolute), git_sha, run_id, candle_qlora_training_steps_executed, candle_qlora_skips_short_seq, finetune_contract_digest, adapter_tag, base_model, launch_argv[]`. **No top-level `lr`, `max_runtime_secs`, `use_rslora` or `curriculum`.** lr, cap and rsLoRA exist only inside `launch_argv` (`"--lr","1.2e-5"`, `"--max-runtime-secs","16200"`, `"--use-rslora"`). |
| `training_skip_stats.json` [VERIFIED: 27B file, quoted] | `"schema": "vox_mens_training_skip_stats_v1"`, `optimizer_steps_executed`, `micro_steps_executed`, `skip_no_supervised_positions`, `skip_short_seq`, `skip_curriculum`, `skip_token_id_oob`, `no_supervised_skip_rate`. |
| `run_summary.json` [VERIFIED] | `capped`, `global_step`, `optimizer_step_count`, `final_loss_ema`, `avg_train_loss`, `avg_val_loss_last_epoch`, `total_tokens`, `wall_secs`. |
| `train-record.json` [VERIFIED] | `"status": "capped"` (values from `record_status`: `capped`/`trained`/`not_trained`, `train_record.rs:262-268`), `epochs`, `seq_len`, `max_runtime_secs`, `optimizer_steps`, `micro_steps`, `preset`, `spoke`, `backend`, `"truncated_rows": null`, `"prompt_trimmed_rows": null`. |
| `telemetry.jsonl` `train_complete` payload [VERIFIED: cuda finalize.rs:300-314; metal :268-285] | `global_step, optimizer_step, skip_no_supervised_positions, skip_short_seq, skip_curriculum, skip_token_id_oob, final_adapter, run_id, final_loss_ema, wall_secs, capped` (metal adds `peak_metal_allocated_bytes`). Several `train_complete` events can sit in one file (4B has two, different `run_id`s): read the LAST one matching `run_summary.run_id`. |
| Gate receipt `gate_receipt.<spoke>.json` [VERIFIED: key list on qwen38_27b] | `gates, inputs, leakage_verified, overall_passed, policy, policy_blake3, policy_commit, prompt_layout, provenance, relative, run_dir, schema, spoke, verdict, verdict_reason, ...`. |

`training_manifest_digest` is **not** a sha256 of the manifest file bytes (4B: file sha256 `a590f4a9...` vs card `500f0696...`) [VERIFIED: shasum/jq]; do not use it as a change detector.

**Proposed evidence rules** (design, `[ASSUMED]` = needs planner/user confirmation; the cause-field vocabulary is from D-663-4/5):

| Class | Evidence that assigns it (mechanical where possible) | `cause_fields` it may blame | Notes |
|-------|--------------------------------------------------------|-----------------------------|-------|
| `gate_bookkeeping` | The verdict is an artifact of the judge, not the weights: receipt `needs_re_gate`; `prompt_layout: legacy` with a training-format difference; `leakage_verified: false`; INCONCLUSIVE due to power; or a re-gate of the same `adapter_sha256` changes the verdict | none (empty list) | Because `cause_fields` is empty, no `trained` attempt can satisfy the cause-change rule, so a new weights attempt is refused. That is the intended meaning (fix the gate, do not retrain). Planner must confirm this reading. |
| `data` | Same data hash across a regress; truncation/curriculum/short-seq skip rates high; `data_slice_histogram` missing the lane that lost; leakage | `corpus_hash`, `train_data_sha256` | `train_data_sha256` differs between the 0.8B/2B and 4B/9B/27B runs [VERIFIED: card values], so it is a usable change detector. |
| `hyperparameters` | Under-training (steps, epochs completed), lr, effective LoRA scale, seq_len/truncation, grad_accum differ from sibling sizes or are far from the preset | `lora_alpha`, `lora_rank`, `use_rslora`, `lr`, `epochs`, `seq_len`, `grad_accum`, `steps`/`max_runtime_secs` | Needs manifest fields not at top level today (lr, use_rslora, max_runtime_secs): parse `launch_argv` at record time and store parsed values in the snapshot. |
| `capacity_limit` | Only permitted when the most recent counted attempt's preflight is **clean** (not capped, truncation under threshold, scale within the sibling band, steps at least a sibling-comparable floor) AND written evidence is non-empty; ends the cell | n/a | Refuse the diagnosis if the latest attempt is capped/incomplete: an under-trained run cannot evidence a capacity limit. This blocks diagnosing the current 27B run as capacity-limited. |

**Cause-change check (D-663-5):** snapshot a whitelist at record time and compare restricted to blamed fields: `lora_rank, lora_alpha, use_rslora, lr, epochs, seq_len, grad_accum, steps, max_runtime_secs, corpus_hash, train_data_sha256, base_revision`; `seed` is excluded and never counts. Comparison is against the previous `trained` entry (not logged kinds). A field that is `unverified` on either side counts as NOT changed (never infer a change from missing data).

### 2. Where the manifest and `capped` flag are written; truncation and skip sites

- `capped` is set only by the wall-clock cap: `capped = true` at two sites per plugin when `config.max_runtime_secs` elapsed: cuda `training_loop/mod.rs:1137` (mid-epoch, after an optimizer step) and `:1176` (epoch-end flush, "stopping before validation"); metal `:1116` and `:1155` [VERIFIED: grep + read of cuda 1100-1190]. It flows to `finalize` as a parameter (`finalize.rs:162` cuda, `:143` metal) and is written to telemetry `train_complete` (`:312`/`:282`) and `run_summary.json` (`:358`/`:328`) [VERIFIED].
- `train-record.json` is written by `vox-ml-cli` (`populi/train_record.rs`), `status` from `run_summary.json capped` [VERIFIED: `record_status`, train_record.rs:262-268, quoted `Some(s) if train_ok && s["capped"] == true => "capped"`]. It already reads `truncated_rows` and `prompt_trimmed_rows` from the run summary or manifest (`train_record.rs:358-368`) and the adapter-card writer reads them too (`train_arm.rs:1046-1056`), but **no plugin writes them** (both are `null` in all five runs). Writing them into `run_summary.json` lights up two existing consumers.
- Where over-length is decided: `try_encode_training_step` in `crates/vox-plugin-mens-candle-core/src/candle_qlora_train/training_loop/encoding.rs:90-152`: `raw_token_len = enc.get_ids().len()` (:144) then `crate::training_text::fit_to_seq_len(ids, prefix_len, config.seq_len)` (:147-148, definition `training_text.rs:203-223`). Over-length rows are **truncated, never skipped**: `SkipShortSeq` is only returned for `ids.len() < 2` (:150) or a missing prompt/response (:108, :116). `fit_to_seq_len` either tail-truncates (`ids.truncate(seq_len)`, clipping the supervised answer) or trims the prompt middle and reports `trunc_offset > 0`.
- The cheapest counting site: the `TryEncodeOutcome::Encoded(enc)` arm already has `enc.raw_token_len` and `enc.trunc_offset`; both plugins do `total_tokens += enc.raw_token_len;` right there (cuda `training_loop/mod.rs:484`, metal `:485`) [VERIFIED]. Count `raw_token_len > config.seq_len` (truncated), `trunc_offset > 0` (prompt trimmed), and their difference (answer clipped = truncated and not trimmed). The loop is duplicated per plugin (not in `-core`), so there are two increment sites.
- Touch list to add counters, per plugin: `candle_qlora_train/mod.rs` (`TrainingLoopStats` is `#[derive(Debug, Clone, Copy, Default)] pub(super) struct`, cuda `:228-234`, metal `:~255-260`), `training_loop/mod.rs` (counter declaration near `:324`/`:321`, increment, and the `TrainingLoopStats { .. }` construction at cuda `:1233-1239`, plus the `train_log::SkipCounts` progress struct only if progress lines should show it), `finalize.rs` (telemetry payload and `training_skip_stats.json` JSON: cuda `:300-337`, metal `:268-304`, and `run_summary.json` for the `train_record` consumers). Resume paths (`resume_*`) reset local counters; document that counts cover the current process only.
- Bumping `"schema": "vox_mens_training_skip_stats_v1"` is low risk: no reader keys on the string. Writers: the two finalize files; `hub_sync.rs:48` only lists the file name for upload; one architecture doc mentions it [VERIFIED: rg]. Every existing run directory has `v1`, which has no truncation data: the preflight MUST report truncation as `unknown` for v1 stats, never `0`.
- **`skip_curriculum` explanation.** `SkipCurriculum` is returned only by `if config.curriculum && pair.difficulty.unwrap_or(5) > max_difficulty` (`encoding.rs:97`, quoted). `max_difficulty_for_epoch` (core `curriculum.rs`) returns 10 when curriculum is off and otherwise the schedule (`defaults.curriculum_schedule`: epoch 1 `4`, epoch 2 `7`, epoch 3 `10` [VERIFIED: mens/config/domain-profiles.yaml:22-25]), so rows without a difficulty (default 5) are skipped in epoch 1 and rows above 7 in epoch 2. In the five runs `launch_argv` has no `--curriculum`, but domain `harness` was applied (`--domain harness`); in git `07a7005b0` (the runs' `git_sha`) `domain-profiles.yaml` has no `curriculum: false` for harness (only lines 20/22/26/51/55 mention curriculum) so it inherited `defaults.curriculum: true`; the override arrived in `da8c04dbc` (2026-12-05 01:56), and `git merge-base --is-ancestor da8c04dbc 07a7005b0` is false [VERIFIED]. The count is the same for 2 and 3 epochs (222 at 0.8B with 3 epochs and 2B with 2 epochs) because epoch 3's threshold is 10, and it moves 222 to 239 together with the training file, not with seq_len: `planned_steps_total` 2230 (2 epochs, so 1115 pairs/epoch) for the `9d9bf14c...` runs vs 2548 (1274 pairs/epoch) for the `461cf6c2...` runs [VERIFIED: telemetry `train_start` + adapter cards]. The "1115/1274 pairs" reading is arithmetic inference. This leaves the claim "curriculum silently dropped about 10 to 19 percent of rows in epochs 1 and 2 of every v99 harness run" as a code-and-data-consistent finding, not directly observed (no log line from the run is retained).

### 3. Existing preflight code, its schema, and sibling LoRA presets

- Two unrelated "preflights" exist. (a) `crates/vox-ml-cli/src/commands/mens/preflight.rs` is the B8.1 data-sufficiency report reader (`DataSufficiencySpike`, "ready/blocked spokes"), not touched per D-663-6 [VERIFIED: preflight.rs:1-60]. (b) The training preflight is `vox-populi::mens::tensor::preflight_train` (`TrainingPreflightRecord`, fields `schema_version`, `contract_digest`, `execution_kernel`, optional `notes`), written **at train start** to `training-preflight.json` by `lora_train.rs:42-47` [VERIFIED]. Every run's file is just `{"schema_version":"vox.mens.preflight.v0","contract_digest":"cb5453f5bd83349c","execution_kernel":"qlora"}` [VERIFIED: 4B file].
- Consequence: capped/truncation facts do not exist when (b) runs. D-663-6's "capped-run detection (reads `train_complete` telemetry)" must be a **post-run** step. Recommended: `attempt_preflight(run_dir, ledger_siblings) -> PostRunPreflight { capped, status, epochs_completed, truncation: Known{..}|Unknown, scale: {alpha, rank, use_rslora, effective, siblings[], flags[]}, clean: bool }`, invoked by `vox mens attempt record`, and merged into `training-preflight.json` as an optional object `post_run` (read-modify-write, keep the three required keys intact).
- Schema extension is additive: `contracts/mens/training-preflight.schema.json` already has `"additionalProperties": true`, requires only `schema_version`, `contract_digest`, `execution_kernel` [VERIFIED: file read]. Add `post_run` to `properties` (optional object). The existing test `training_preflight_schema_validation.rs` validates a good record and a missing-digest record; extend it with one `post_run` case. It requires feature `mens-train`.
- **LoRA sibling comparison source.** `contracts/mens/training-presets.v1.yaml` lists preset **ids only** (no alpha) [VERIFIED: read]. Preset alphas live in code: `crates/vox-populi/src/mens/tensor/preset_schema.rs:443-492`: `qwen35_0_8b/2b/4b/9b` `rank: 16, alpha: 32.0`; `qwen38_27b` `rank: 32, alpha: 64.0` [VERIFIED, quoted]. The v99 harness runs did not use preset values: they passed `--rank 16 --alpha 16` (0.8B to 9B) and `--rank 16 --alpha 8 --use-rslora` (27B) [VERIFIED: launch_argv]. So "siblings" must be the **ledger's own other-size cells** of the same spoke (manifest snapshots), with the preset default as a secondary reference only.
- **Effective scale.** `PopuliAdapterManifestV3::effective_alpha_f64` returns `alpha * sqrt(rank)` when `use_rslora` and `scale = effective_alpha / rank` [VERIFIED: crates/vox-plugin-mens-candle-core/src/adapter_schema_v3.rs:110-119, quoted `(self.alpha as f64) * (self.rank as f64).sqrt()`], i.e. `alpha/sqrt(rank)`. The training config passes `use_rslora` into qlora-rs (`candle-cuda mod.rs:615`) [VERIFIED] but I did not read qlora-rs, so that training uses the same formula is `[ASSUMED]`. With rank 16: 27B scale `8 * 4 / 16 = 2.0`, siblings `16 / 16 = 1.0` (formula applied to the quoted values). The roadmap sentence "flags the 27B run's alpha 8 against 16" is true of raw alpha, but the preflight should report both raw alpha and effective scale, and flag when they disagree in direction.
- The cuda and metal training configs are built outside the plugins; `use_rslora` is only a CLI flag (`action_populi_enum.rs:266`) and is absent from `training_manifest.json` top-level keys. Recommend adding `lr`, `use_rslora`, `curriculum` (effective) and `max_runtime_secs` as top-level manifest keys (additive; the manifest has `manifest_schema_version: 5`) so the preflight stops parsing `launch_argv`. Until then parse `launch_argv` defensively.

### 4. Crate placement and the mirror structure

- `vox-populi::mens` is the right home. `vox-populi/Cargo.toml` `mens` feature already enables `dep:vox-eval`, `dep:vox-bounded-fs`, `dep:sha3`, `dep:anyhow`, `dep:serde_yaml` [VERIFIED: Cargo.toml lines ~48-62]; the ledger needs only serde/serde_json/std/`vox_bounded_fs`/`vox_crypto`. `vox-ml-cli` depends on it (`vox-populi = { workspace = true, optional = true }`, features `mens-base`/`gpu`) [VERIFIED: vox-ml-cli/Cargo.toml:15,20-23,63]. `vox-gui` has `vox-orchestrator = { workspace = true }` (Cargo.toml:23) and **no** `vox-populi` edge; it reads the gate through `vox_orchestrator::catalog::{GateFlag, gate_flag, ...}` re-exported at `catalog.rs:1166-1169` under `#[cfg(feature = "runtime")]` [VERIFIED, quoted `pub use vox_populi::mens::gate_flag::{ GateFlag, gate_flag, ...}`]. So: no `contracts/ci/crate-edges.allow.v1.json` change anywhere. The GUI scorecard reader is one more `pub use vox_populi::mens::attempt_ledger::{cell_scorecard, CellRow}` line in `catalog.rs` (Phase 662-06 kept growth to ~38 lines of a 40 limit; one line is fine).
- Mirrors: `frozen_baselines.rs` (369 lines): index consts, `deny_unknown_fields` structs, `load_index(root)`, pure helpers, `bound_inputs`. `gate_flag.rs` (180 lines): pure reader returning a typed flag with `unknown(reason)` on unreadable data, `workspace_root()` that is never derived from a run dir. `gate_status.rs` (338 lines): `collect_rows(runs_dir, root)`, `GateStatusRow`, `output(args, root) -> String` so every flag is tested on a string, and `--json` returns `{schema, generated_unix, source_commit, rows}`. Copy the `output(args, root) -> String` testing pattern for `attempt status`.
- `vox-ml-cli` wiring for a new subcommand: the enum variant `GateStatus(...)` is at `populi/mens_tail_subcommands.rs:238` and dispatched at `populi/dispatch.rs:951`; add an `Attempt(AttemptArgs)` sibling. Module declaration style is `pub mod preflight;` in `commands/mens/mod.rs:62`.
- God-object/size: keep new Rust files under ~500 non-blank lines (governance Error at 500) [CITED: docs/agents/governance.md:68-70]; put tests in sibling files like 662 did.

### 5. 4B / 27B run directories and training manifests (read-only, main checkout)

All five run directories exist at `/Users/brbrainerd/dev/vox/mens/runs/v99-harness-v2-<size>/` (0_8b, 2b, 4b, 9b, 27b). Values read this session:

| Size | rank/alpha | seq_len | epochs | grad_accum | lr | cap (s) | opt steps / micro | capped | `train-record.status` | `skip_curriculum` | `train_data_sha256` (card) | epochs completed (telemetry) |
|------|-----------|---------|--------|-----------|----|---------|-------------------|--------|-----------------------|-------------------|----------------------------|-----------------------------|
| 0.8B | 16 / 16.0 | 1536 | 3 | 4 | 4.0e-5 | 3300 | 169 / 670 | **true** (wall 3300.33) | capped | 222 | 9d9bf14c... | e1, e2 logged; e3 reached 670 of ~674 expected (inference), cap tripped before validation |
| 2B | 16 / 16.0 | 1536 | 2 | 4 | 2.5e-5 | 5100 | 110 / 434 | **false** | trained | 222 | 9d9bf14c... | e1, e2 |
| 4B (final dir state) | 16 / 16.0 | 1024 | 2 | 4 | 2.0e-5 | 4500 | 114 / 454 | **true** (wall 4541.6) | capped | 239 | 461cf6c2... | e1 + 120 micro-steps into e2 |
| 9B | 16 / 16.0 | 1024 | 2 | 4 | 1.5e-5 | 8400 | 138 / 550 | **true** (wall 8439.4) | capped | 239 | 461cf6c2... | e1 + 213 into e2 |
| 27B | 16 / **8.0** | 1024 | 2 | 8 | 1.2e-5 | 16200 | **44** / 350 | **true** (wall 16414.0) | capped | 239 | 461cf6c2... | e1 + 16 into e2 |

Source commands: `jq` on `training_manifest.json` (including `launch_argv`), `training_skip_stats.json`, `run_summary.json`, `train-record.json`, `telemetry.jsonl`, and the tracked adapter cards. Quotes: 27B `"alpha": 8.0`, `"seq_len": 1024`, `"epochs": 2`, `"candle_qlora_training_steps_executed": 44`, `"capped": true`, `"status": "capped"`, `"max_runtime_secs": 16200`, `"--use-rslora"` present in the 27B `launch_argv` and absent in the other four [VERIFIED].

**4B has two runs in one directory.** `telemetry.jsonl` carries two `train_start`/`train_complete` pairs [VERIFIED]: run `20261204T203737Z` (`capped:false`, 110 optimizer steps, 434 micro-steps, `final_loss_ema 0.6607`, wall 6459 s, `skip_curriculum 222`, planned 2230) and run `20261204T225618Z` (`capped:true`, 114 optimizer steps, 454 micro-steps, `final_loss_ema 0.7749`, wall 4541.6 s, `skip_curriculum 239`, planned 2548). The surviving `training_manifest.json` and the tracked 4B `adapter_card.json` (created `2026-12-05T00:12:28Z`, which equals second start 22:56:18Z + 4541.6 s) belong to the **second, capped, seq 1024** run, so the PASS (31/13, p = 0.0096) judges the capped adapter. The **first run's seq_len is not recorded anywhere I found**: its manifest was overwritten and `train_start` has no seq_len. Its `planned_steps_total` (2230/558) equals the 2B run's (seq 1536), which makes 1536 likely but it is `[ASSUMED]`. The first run's adapter was overwritten, so it has no receipt. Any "seq 1536 vs 1024" 4B comparison is also confounded by a different training file (`9d9bf14c` vs `461cf6c2`) and an unrecorded first-run lr; the data supports recording it as **confounded**, not as a clean seq_len comparison.

**Not recoverable:** the training JSONL (`target/dogfood_v99/harness_train_v2/` does not exist in the main checkout), so truncation and per-row difficulty cannot be recomputed offline; `training_data_scanned: 0` / `leakage_verified: false` in the receipts for the same reason. Per-epoch step counts are logged `step` events (sampled), not totals.

### 6. Axis side

- **Current structure.** `MensTrainingView.tsx` is 2851 lines [VERIFIED: wc]. `INITIAL_LADDER` is at `:330-447` with six rungs `0.6B, 1.7B, 4B, 8B, 14B, 32B` (legacy Qwen3, **not** the v99 ladder 0.8B/2B/4B/9B/27B) and seven hard-coded states per rung, e.g. `:340` `vox_lang: { state: 'gated', detail: 'TRAINED + GATED', sub: '96% pass@1' }`; state type `CellStateKind = 'gated' | 'afk_running' | 'queued' | 'remote_ready'` (`:222`). Columns come from `INITIAL_SPOKES` (`:238-~330`: `vox_lang, rust_workspace, structured_shell, mcp_tool_chain, agent_harness, speech_to_code, populi_mesh, skill_creation`), which match **no** gate-status spoke name (those are the domain-profile names `vox-lang`, `rust`, `harness` [VERIFIED: awk over domain-profiles.yaml eval_gate rows]). State: `const [ladderRows, setLadderRows] = useState<LadderRungRow[]>(INITIAL_LADDER)` (`:833`). Render: table `:2083-2227` (`MatrixCellGlyph` `:462-~520`; cell text from `cell.detail`/`cell.sub`).
- **The backend cells are ignored.** `mens_ladder_status` (Tauri, `mens_run_reports.rs:954-958`, registered `main.rs:306`) returns rungs with `cells: HashMap<String,String>` built by `default_cells_for_size` (`:615-649`, keys `vox-lang, rust-expert, cargo-build, review, oratio-voice`) and `"TRAINED · GATED"` set whenever a root `gate_receipt.json` has `overall_passed` and `substantive_gate_count > 0` (`:802-824`): another legacy green path that bypasses the relative gate. The view's `.then` (`MensTrainingView.tsx:948-993`) merges only `sha`, `floorGb` and sync labels from `status.rungs`; `cells` is dropped.
- **Fabricated writes to remove** (all `setLadderRows` with literal states): `:1249` (`handleUpdateAllFromMaster` turns `remote_ready` into `gated` + `'95% pass@1'`), `:1334` (`afk_running`, `'Epoch 1/3'`), `:1386` (`handleEvalSelectedCellGate` sets `gated` + `'98% pass@1'` **before the command returns**), `:1482` (`gated` + `'96% pass@1'`), `:1560` (`queued`, `'NEW SPOKE'`); the render fallback at `:2157` (`state: 'queued' as const, detail: 'QUEUED IN AFK'`). Removing only `INITIAL_LADDER` would leave these re-introducing fake green on first click.
- **Surest minimal path (recommended).** (1) `crates/vox-gui/src/commands/mens_cell_scorecard.rs`: `#[tauri::command] pub async fn mens_cell_scorecard() -> Result<CellScorecardDto, String>`, built from `vox_orchestrator::catalog::cell_scorecard(root)` (re-exported), register next to `commands::mens_run_reports::mens_ladder_status` at `main.rs:306`. (2) New `CellScorecard.tsx` renders rows `{spoke, size, verdict, attempts:{counted,cap,logged}, diagnosis, gate_flag}`; verdict through `GateBadge`/`parseGateFlag` (`GateBadge.tsx`), text `not trained` for a cell with no ledger entry and no receipt, **never** a green glyph. (3) In `MensTrainingView.tsx`, drop `INITIAL_LADDER` cell data (keep rung metadata: size, name, sha, floor, sync badge), delete the five fabricated writes, and mount `<CellScorecard/>` in place of the matrix body; the file already grew by exactly two lines in 662-07 as a discipline, so put logic in the new component. Rows should be the grid `eval_gate` spokes (`vox-lang, rust, harness`, via `DomainProfilesFile`) by the five ladder sizes from `frozen-baselines.v1.json` (`0.8B, 2B, 4B, 9B, 27B`) [VERIFIED: jq on the index]; `rust` and `vox-lang` cells read `not trained` unless a ledger file exists (deferred per CONTEXT).
- **Existing mock harness.** `e2e/lib/tauriMock.ts`: `case 'mens_run_reports'` at `:2098`, `case 'mens_ladder_status'` at `:2162`; the 662 spec wires `addMockInitScript(page, installTauriMock, 'mens')` and `addInvokeOverrides(page, { responses: { mens_run_reports: {...} } })`, then `page.goto('/')` [VERIFIED: e2e/mens-gate-badge.spec.ts:36-57]. Screenshots are written to `crates/vox-gui/ui/review-bundle/latest/` and are not committed (`OUT_DIR` + `evidence-asset-ban`). Add a default `case 'mens_cell_scorecard'` to `tauriMock.ts` returning a fixture (all `not trained`) so unrelated specs do not break, and override per state in the new spec. States to step: `not trained`, trained 1/3 passed, 3/3 exhausted (diagnosis shown), capacity-limit ended, capped logged-not-counted, `needs_re_gate`/failed badge, malformed payload.
- No existing test or e2e asserts the fake strings (`rg` for `TRAINED + GATED|AFK IN PROGRESS|QUEUED IN AFK` over `e2e`/`src` test files returned nothing), so removal is safe test-wise. A new Tauri command also changes `contracts/reports/gui-surface-coverage.v1.json` (it lists `mens_ladder_status`); that file is already modified in this worktree's parent and is regenerated by CI `ssot-autoregen`, so do not hand-edit it. Note: `phase 662` has a UI contract (`662-UI-SPEC.md`); this phase has "UI hint: yes", so a short UI-SPEC for the scorecard (columns, empty/exhausted/ended states) is advisable before planning.

### 7. Seeding facts the planner needs (from Sections 1, 5)

- Tracked inputs per size: `contracts/reports/mens/v99-regate/<label>/adapter_card.json` + `gate_receipt.harness.json` (the tracked dirs contain **no** `training_manifest.json`, so seed values for steps/seq_len/lr/cap must be read once from the main-checkout run dirs and written into the tracked ledger as a snapshot). Seed by a `.vox` script (`vox run`), per the VoxLang-first glue rule; no `.sh`/`.py`.
- A no-home-paths test (pattern in `v99_regate_tests.rs`, "no home paths") must run over the ledger directory.
- The `adapter_sha256` field in each card is the dedup key for `regate`.

## Common Pitfalls

### Pitfall 1: Seeding all five as `trained` contradicts D-1 (decision needed)
**What goes wrong:** D-663-8 seeds five `trained` entries. `train-record.json` says 0.8B, 4B, 9B, 27B are `capped`; only 2B is `trained`. A ledger that obeys D-663-3/D-1 would show 2B at 1/3 and four `capped` log entries at 0/3.
**How to avoid:** resolve Open Question 1 first; implement `derive_kind` from `train-record.json`, so seeding goes through the same code path as real records (no special-case writer).
**Warning signs:** a test that seeds then asserts n/3 = 1 on 27B passes only if the seeder bypasses `derive_kind`.

### Pitfall 2: Raw alpha is not LoRA scale
**What goes wrong:** the preflight flags 27B for `alpha 8 < 16` and recommends raising alpha, but that run used `--use-rslora`, so its effective scale (`alpha/sqrt(rank)` = 2.0) is twice the siblings' (1.0).
**How to avoid:** report `lora_alpha`, `use_rslora` and the effective scale; compare effective scale across siblings; flag direction explicitly. Parse `use_rslora` from `launch_argv` until the manifest carries it.

### Pitfall 3: Truncation `0` vs `unknown`
**What goes wrong:** old runs have `training_skip_stats` v1 with no truncation field; treating absence as 0 reports "no truncation" for all seeded cells.
**How to avoid:** `enum Truncation { Known{..}, Unknown }`; v1 files and `train-record.truncated_rows: null` map to `Unknown`.

### Pitfall 4: The manifest is overwritten; the run dir is not a record
**What goes wrong:** the 4B dir holds two runs, the manifest describes only the second, the first run's adapter is gone. Referencing a run dir from the ledger loses history.
**How to avoid:** snapshot the whitelisted fields (and the run's `run_id`) into the tracked entry at record time; parse the LAST `train_complete` whose `run_id` matches `run_summary.run_id`; record a first-run-only fact as `unverified`.

### Pitfall 5: Planned steps are not a completion signal under packing
**What goes wrong:** 2B finished (`capped:false`) with 434 micro-steps against `planned_steps_total` 2230. With `--sequence-packing` micro-steps are bins, far fewer than pairs x epochs. A "steps done / planned" ratio would call a finished run incomplete.
**How to avoid:** completeness = `capped == false` and `train-record.status == "trained"`, plus epochs-completed from `epoch_complete` events; never a steps ratio.

### Pitfall 6: A capped run can be 99% done
**What goes wrong:** 0.8B tripped the cap within a few micro-steps of finishing epoch 3 (wall 3300.33 s against `max_runtime_secs 3300`). The rule is still mechanical (`capped` means incomplete, D-1); the human-facing text should state how far it got (epochs completed) so the operator can choose to re-run with a longer cap, which changes the diagnosed cause (`max_runtime_secs`).

### Pitfall 7: Seed-diagnosis conclusions that the data cannot carry
27B cannot be diagnosed `capacity_limit` (capped, 44 optimizer steps, epoch 2 barely started). The 4B 1536-vs-1024 comparison is confounded (Section 5). Record these as diagnoses with explicit `unverified`/`confounded` evidence flags rather than as clean findings (D-663-7 "never invent values").

### Pitfall 8: Home paths and absolute references in tracked JSON
`training_manifest.json` has `/Users/...` paths; telemetry `train_start.output` too. Whitelist fields; relativize any path; add the no-home-paths test.

### Pitfall 9: Adding a CLI command touches five contract files
The 662 precedent (commit `81845855b`, "register mens gate-status") changed `contracts/capability/capability-registry.yaml`, `contracts/cli/command-registry.yaml`, `contracts/operations/catalog.v1.yaml`, `contracts/reports/operations-catalog-inventory.v1.json` and `docs/src/reference/cli.md` (the generated `cli-command-surface` page was left to `ssot-autoregen`) [VERIFIED: git show --stat]. Do the same for `mens attempt record`/`status` and update the `cli.md` doc-parity list (`:743`). Generated files are not hand-edited.

### Pitfall 10: Mutation proofs must be marker-guarded
Project rule (AGENTS.md): verify guards by mutation with a before/after presence check of the edit. Required proofs: disable the 3-attempt cap, disable the capacity-limit refusal, disable the cause-unchanged check, make `derive_kind` count `capped`, break the seed-exclusion (count a seed change), and remove the `unknown`-not-changed rule. Each must make a named test fail.

### Pitfall 11: Path traversal via `--spoke`/`--size`
Ledger file path is `<spoke>/<size>.v1.json`. Validate `spoke` against domain-profile names and `size` against the frozen index sizes before building a path; never accept separators. `workspace_root()` must not be derived from the run dir (`gate_flag.rs:164-168` doc).

## Code Examples

### Run-dir facts the preflight reads (verified values)
```json
// training_skip_stats.json (27B), schema to be bumped to v2 with truncation keys
{ "schema": "vox_mens_training_skip_stats_v1", "optimizer_steps_executed": 44,
  "micro_steps_executed": 350, "skip_short_seq": 0, "skip_curriculum": 239 }
// train-record.json (27B)
{ "schema": "vox_mens_train_record_v1", "status": "capped", "epochs": 2, "seq_len": 1024,
  "max_runtime_secs": 16200, "truncated_rows": null, "prompt_trimmed_rows": null }
```

### Counting site (cuda `training_loop/mod.rs:484`, metal `:485`)
```rust
// existing: `total_tokens += enc.raw_token_len;`   (inside the Encoded arm)
// proposed additions (both plugins):
// if enc.raw_token_len > config.seq_len { truncated_rows += 1; }
// if enc.trunc_offset > 0 { prompt_trimmed_rows += 1; }            // prompt middle removed
// if enc.raw_token_len > config.seq_len && enc.trunc_offset == 0 { answer_clipped_rows += 1; }
```
Source: `encoding.rs:144-150` (`raw_token_len`, `fit_to_seq_len`), `training_text.rs:203-223`. Counts are per row visit (rows seen once per epoch); also write `rows_seen` so a rate is computable.

### Ledger entry shape (proposed; field names follow D-663-3/4/5)
```json
{ "schema": "vox_mens_attempt_ledger_v1", "spoke": "harness", "size": "27B",
  "entries": [ { "seq": 1, "kind": "capped", "run_id": "20261205T033215Z",
    "adapter_sha256": "<card>", "receipt": { "file": "contracts/reports/mens/v99-regate/qwen38_27b/gate_receipt.harness.json", "blake3": "<digest>", "verdict": "fail" },
    "manifest": { "lora_rank": 16, "lora_alpha": 8.0, "use_rslora": true, "lr": 1.2e-5, "epochs": 2, "seq_len": 1024,
                  "grad_accum": 8, "steps": 44, "max_runtime_secs": 16200, "corpus_hash": "e938858ab1b62305",
                  "train_data_sha256": "461cf6c2...", "base_revision": "37561816..." },
    "preflight": { "capped": true, "truncation": "unknown", "scale": { "effective": 2.0, "siblings": [1.0] } },
    "diagnosis": { "class": "hyperparameters", "cause_fields": ["steps","max_runtime_secs"], "evidence": "..." } } ] }
```

## State of the Art

| Old Approach | Current Approach | When Changed | Impact |
|--------------|------------------|--------------|--------|
| Hard-coded ladder + optimistic UI writes | Ledger + receipts through `gate_flag` | this phase | removes fake green |
| `training-preflight.json` = contract digest only | add optional post-run block | this phase | capped/truncation visible before an attempt counts |
| Absolute gate floors | Relative gate vs frozen base | Phase 662 | verdict source of truth |

**Deprecated/outdated:** the `mens_ladder_status` `"TRAINED · GATED"` cells (`mens_run_reports.rs:802-824`) are a legacy green path; leave unused by Axis or neutralize, but do not feed the scorecard.

## Runtime State Inventory

Not a rename/refactor/migration phase. One note: ignored local state matters for tests: `crates/vox-gui/ui/dist` and the triple-suffixed sidecars under `target/release/` exist in this worktree [VERIFIED: ls], per 662-07; nothing to migrate.

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | qlora-rs applies rsLoRA as `alpha/sqrt(rank)` in training (only the adapter-schema formula was read) | 3, Pitfall 2 | Effective-scale comparison misstates 27B vs siblings |
| A2 | First 4B run (`20261204T203737Z`) used seq_len 1536 (inferred from equal `planned_steps_total` with the 2B 1536 run) | 5 | The "1536 vs 1024" label would be wrong; record as unverified |
| A3 | 1115 vs 1274 "pairs per epoch" (planned_steps_total / epochs) is the training-set row count | 2, 5 | Wrong data-change magnitude; the data-hash difference stands regardless |
| A4 | An empty `cause_fields` for `gate_bookkeeping` should refuse a new `trained` attempt | 1 | If users expect a retrain after a bookkeeping fix, the rule over-blocks |
| A5 | `capacity_limit` requires a clean latest preflight plus written evidence | 1 | Threshold values (truncation, sibling band) are design choices, not code facts |
| A6 | Passing attempts may carry `diagnosis: null` (LEDG-01 wording implies a class on every attempt) | Open Q2 | Schema/CLI would otherwise force a fake class on a PASS |
| A7 | 0.8B reached about 670 of ~674 micro-steps before the cap (extrapolated from epoch 2 = 241) | 5, Pitfall 6 | Only affects wording, not the mechanical `capped` rule |
| A8 | The `curriculum` row-skip fraction (about 10 to 19 percent) is reconstructed from counts, not logged | 2 | Describe as consistent evidence, not measurement |

## Open Questions

1. **Seeded attempt counts (D-663-8 vs D-1).**
   - Known: 0.8B, 4B, 9B, 27B are `capped` (`train-record.status`); only 2B is `trained`; the 4B dir also hides a completed earlier run with no receipt.
   - Unclear: whether the user wants D-1 applied to the seeds.
   - Recommendation: apply D-1 mechanically (2B `trained` 1/3; four `capped` logs at 0/3, including the 27B FAIL). Ask the user because it changes what "27B n/3" shows and which cells are "exhausted".
2. **Diagnosis on passing attempts.** Recommend `diagnosis: null` only when the receipt verdict is `pass` (LEDG-01 text vs four fixed classes).
3. **Late diagnosis.** Recommend recording the diagnosis with the attempt; if one must be added later without rewriting entries, add an append-only `kind: "diagnosis"` amendment (not in D-663-3's four kinds). Needs a decision.
4. **Refusal scope after `capacity_limit`.** Recommend refusing only `trained` entries; still allow `regate`/`capped`/`incomplete` logs.
5. **Scorecard grid.** Which spokes appear: recommend the three `eval_gate` profiles x five frozen sizes; legacy Axis columns (`vox_lang`, `rust_workspace`, ...) are not real gated spokes.
6. **Manifest additions.** Adding top-level `lr`, `use_rslora`, `curriculum`, `max_runtime_secs` to `training_manifest.json` is additive but touches both plugins' manifest writer (`finalize_candle_qlora_training_manifest`); decide whether to do it now or keep parsing `launch_argv`.

## Environment Availability

| Dependency | Required By | Available | Version | Fallback |
|------------|------------|-----------|---------|----------|
| node | vitest/Playwright | yes | v26.13.1 | - |
| pnpm | UI tests | yes | 12.23.0 | - |
| cargo-nextest | Rust tests | yes | `/Users/brbrainerd/.cargo/bin/cargo-nextest` | `cargo test` |
| `crates/vox-gui/ui` deps and `dist` | e2e | yes (`dist`, node_modules present) | - | `pnpm install && pnpm build` |
| tauri sidecars `target/release/vox-*-aarch64-apple-darwin` | `cargo test -p vox-gui` | yes (stand-ins) | - | see 662-07 notes |
| Main-checkout run dirs | seeding values | yes (read-only) | - | none; values are copied into the tracked ledger once |
| GPU | nothing in this phase | n/a | - | no retraining (D-3) |

**Missing dependencies with no fallback:** none.

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | cargo-nextest (Rust), vitest + Playwright (UI) |
| Config file | existing (no change) |
| Quick run command | `cargo nextest run -p vox-populi --features mens attempt_ledger attempt_preflight` |
| Full suite command | not used locally (hosted CI owns it; AGENTS.md fast-verification rules) |

### Phase Requirements to Test Map
| Req ID | Behavior | Test Type | Automated Command | File Exists? |
|--------|----------|-----------|-------------------|-------------|
| LEDG-01 | record + status round trip; schema validates a written ledger | unit + schema | `cargo nextest run -p vox-populi --features mens-train attempt_ledger` | no, Wave 0 |
| LEDG-01 | `status` prints n/3 and diagnosis (`output(args, root) -> String`) | unit | `cargo nextest run -p vox-ml-cli attempt` | no, Wave 0 |
| LEDG-02 | 4th trained attempt refused | unit | `... attempt_ledger fourth_attempt` | no |
| LEDG-02 | any trained attempt after `capacity_limit` refused; logs allowed | unit | `... capacity_limit` | no |
| LEDG-02 | unchanged blamed field refused; seed-only change refused; `unverified` side counts as unchanged | unit | `... cause_unchanged` | no |
| LEDG-03 | capped / regate / incomplete logged, n unchanged; `derive_kind` from `train-record.json`, same `adapter_sha256` is regate | unit (fixture run dirs) | `... derive_kind` | no |
| LEDG-04 | preflight: capped detected from record/summary/last matching `train_complete`; truncation `Unknown` for v1 stats; effective scale with rsLoRA vs siblings | unit | `... attempt_preflight` | no |
| LEDG-04 | plugin counters: truncation and prompt-trim counts for a synthetic over-length row | unit in `vox-plugin-mens-candle-core` (`encoding.rs` tests) + loop-level counting test per plugin | `cargo nextest run -p vox-plugin-mens-candle-core encoding` (and `-p vox-plugin-mens-candle-cuda` / `-metal` compile checks) | partial |
| LEDG-04 | training-preflight schema accepts `post_run` | integration | `cargo nextest run -p vox-populi --features mens-train training_preflight` | extend existing file |
| LEDG-05 | tracked seed ledger loads, schema-valid, no home paths, 2B n=1/3 per decision, 27B diagnosis fields present, unverified fields flagged | unit over tracked data | `... attempt_ledger_seed` | no |
| LEDG-06 | `cell_scorecard` rows: no entry and no receipt => `not trained`; stale receipt shows `needs_re_gate`; unreadable ledger => unknown row, never pass | unit | `... cell_scorecard` | no |
| LEDG-06 | Tauri command returns the same rows (via `gate_test_support` fixtures) | unit | `cargo nextest run -p vox-gui mens_cell_scorecard` | no |
| LEDG-06 | `CellScorecard` + `parseCellScorecard` (malformed payload) | vitest | `pnpm --dir crates/vox-gui/ui exec vitest run src/components/surfaces/Models/CellScorecard.test.tsx` | no |
| LEDG-06 | Playwright stepper, screenshots | e2e | `pnpm --dir crates/vox-gui/ui exec playwright test e2e/mens-cell-scorecard.spec.ts --project=chromium` | no |

### Mutation proofs (each marker-guarded, restore, marker count 0)
Cap off; capacity-limit refusal off; cause check off; seed counted as a change; `capped` counted as `trained`; `unknown` truncation coerced to 0; scorecard maps missing receipt to green; `parseCellScorecard` returns null for malformed.

### Sampling Rate
- **Per task commit:** the single named nextest filter or vitest file for that task.
- **Per wave merge:** `cargo nextest run -p vox-populi --features mens-hf-hub attempt_ledger attempt_preflight gate_flag` and `-p vox-ml-cli attempt gate_status`.
- **Phase gate:** hosted CI; locally only touched crates (`cargo check -p vox-plugin-mens-candle-cuda -p vox-plugin-mens-candle-metal -p vox-gui`). Metal plugin only builds on macOS; the cuda plugin needs a feature/toolchain, so confirm `cargo check` feasibility per host and rely on CI where it cannot run.

### Wave 0 Gaps
- [ ] `attempt_ledger_tests.rs`, `attempt_preflight` tests, fixture run-dir builders (reuse the `gate_test_support` style: caller-owned temp dirs, no `tempfile` dependency in lib code)
- [ ] `contracts/mens/attempt-ledger.v1.schema.json`
- [ ] `CellScorecard.test.tsx`, `mens-cell-scorecard.spec.ts`, `tauriMock.ts` default case
- [ ] a fixture training run dir (train-record, run_summary, skip_stats v1 and v2, telemetry with two `train_complete`)

## Security Domain

`security_enforcement` is not set in `.planning/config.json` (treated as enabled). No auth/session/crypto surface is added.

### Applicable ASVS Categories
| ASVS Category | Applies | Standard Control |
|---------------|---------|-----------------|
| V2/V3 Authentication, Session | no | n/a |
| V4 Access Control | no (local desktop/CLI) | n/a |
| V5 Input Validation | yes | validate `--spoke`/`--size` against profile names and frozen sizes; `deny_unknown_fields`; parse run-dir JSON as untrusted; `parseCellScorecard` at the IPC boundary |
| V6 Cryptography | yes (digests only) | `vox_crypto::facades`; no direct hash crates |
| V12 Files | yes | capped reads via `vox_bounded_fs`; no path built from unvalidated strings; workspace root never derived from a run dir |

### Known Threat Patterns
| Pattern | STRIDE | Standard Mitigation |
|---------|--------|---------------------|
| Path traversal through `<spoke>/<size>` file names | Tampering | allow-list validation before path join |
| A run dir shipping its own `train-record.json` to launder a capped run into `trained` | Spoofing | derive `kind` from files, also require `adapter_sha256` and `run_id` consistency between `run_summary` and the matching `train_complete`; mismatch maps to `incomplete` |
| Rewriting history (editing prior entries) | Tampering | append-only check in `record`; optional `prev_entry_blake3` chain; PR review of tracked JSON |
| Fake green in UI from malformed payload | Spoofing | `parseCellScorecard` returns malformed state rendered as `unknown`, never pass |

## Sources

### Primary (HIGH confidence, files opened this session)
- `crates/vox-populi/src/mens/{frozen_baselines,gate_flag,gate_policy}.rs`, `mod.rs`, `Cargo.toml`
- `crates/vox-ml-cli/src/commands/mens/eval_gate/gate_status.rs`, `preflight.rs`, `populi/{train_record,train_arm,mens_tail_subcommands,dispatch}.rs`
- `crates/vox-plugin-mens-candle-{cuda,metal}/src/candle_qlora_train/{finalize.rs,mod.rs,training_loop/mod.rs}`; `crates/vox-plugin-mens-candle-core/src/{training_text.rs,adapter_schema_v3.rs,candle_qlora_train/training_loop/{encoding,curriculum}.rs}`
- `crates/vox-populi/src/mens/tensor/{preflight_train,lora_train,preset_schema}.rs`; `contracts/mens/{training-preflight.schema.json,training-presets.v1.yaml,frozen-baselines.v1.json}`; `mens/config/domain-profiles.yaml`
- `crates/vox-gui/src/commands/mens_run_reports.rs`, `main.rs:296-312`; `crates/vox-gui/ui/src/components/surfaces/Models/MensTrainingView.tsx`; `e2e/mens-gate-badge.spec.ts`, `e2e/lib/tauriMock.ts`
- `contracts/reports/mens/v99-regate/{batch.v1.json,*/adapter_card.json,*/gate_receipt.harness.json}`
- Run evidence, read-only: `/Users/brbrainerd/dev/vox/mens/runs/v99-harness-v2-{0_8b,2b,4b,9b,27b}/{training_manifest,training_skip_stats,run_summary,train-record,training-preflight}.json`, `telemetry.jsonl`
- git: `07a7005b0`, `da8c04dbc`, `81845855b`; Phase 662 summaries 06, 07, 08

### Secondary / Tertiary
- None. No web or Context7 sources were needed; this is an in-repo phase.

## Metadata

**Confidence breakdown:**
- Standard stack: HIGH, all in-repo and already resolved
- Architecture/placement: HIGH, edges and mirrors read directly
- Run evidence (capped, steps, seq_len, data hashes): HIGH, read from files
- Diagnosis-class rules and thresholds: MEDIUM, a design proposal on verified fields
- rsLoRA training-path formula: LOW until qlora-rs is read (A1)

**Research date:** 2026-12-11
**Valid until:** 2026-12-25 (repo is fast-moving; recheck `train_record.rs` and the plugin loops before planning if other training work lands)
