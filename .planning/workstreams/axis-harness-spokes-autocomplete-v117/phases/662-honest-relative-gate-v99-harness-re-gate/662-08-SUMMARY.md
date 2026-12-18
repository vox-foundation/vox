---
phase: 662-honest-relative-gate-v99-harness-re-gate
plan: 08
subsystem: mens-eval-gate
tags: [mens, eval-gate, v99, regate, receipts, postmortem, vox-script]
status: complete
requires:
  - phase: "662-05"
    provides: "relative receipts, bound inputs, the gate CLI"
  - phase: "662-06"
    provides: "gate-status collect_rows and render_markdown"
provides:
  - "scripts/mens/regate-v99-harness.vox: one recorded batch (stage, gate five sizes with --no-hf-sync, gate-status, track receipts, write batch.v1.json)"
  - "five tracked gate_receipt.harness.json plus batch.v1.json (exit codes 0,0,0,0,1)"
  - "v99_regate_tests.rs: nine tests over tracked data (eight reproduction and consistency checks plus the postmortem table check)"
  - "docs/src/architecture/mens-v99-harness-regate-findings-2026.md, generated from the receipts"
affects: [663]
tech-stack:
  added: []
  patterns:
    - "reproduction tests re-judge from tracked reports under the receipt's own policy commit and compare judged content, ignoring provenance"
    - "a doc table between gate-status markers is asserted equal to render_markdown over tracked receipts"
key-files:
  created:
    - scripts/mens/regate-v99-harness.vox
    - contracts/reports/mens/v99-regate/batch.v1.json
    - contracts/reports/mens/v99-regate/qwen35_0_8b/gate_receipt.harness.json
    - contracts/reports/mens/v99-regate/qwen35_2b/gate_receipt.harness.json
    - contracts/reports/mens/v99-regate/qwen35_4b/gate_receipt.harness.json
    - contracts/reports/mens/v99-regate/qwen35_9b/gate_receipt.harness.json
    - contracts/reports/mens/v99-regate/qwen38_27b/gate_receipt.harness.json
    - crates/vox-ml-cli/src/commands/mens/eval_gate/v99_regate_tests.rs
    - docs/src/architecture/mens-v99-harness-regate-findings-2026.md
  modified:
    - crates/vox-ml-cli/src/commands/mens/eval_gate/mod.rs
key-decisions:
  - "the batch expectations (0,0,0,0,1) were checked, never edited; the measured exit codes equal them"
  - "a tracked-data rerun drops the 'adapter scorer unrecorded' note from the comparison: it names the suites whose untracked checkpoint header carried a scorer id, so it is provenance, not verdict"
  - "tracked reports are verified against the source run modulo the repo path prefix, not byte-for-byte"
requirements-completed: [GATE-08]
actuals:
  tokens: 26000
  tasks: 3
  commits: 4
plan_head_before: 1fefbabc8
plan_head_after: 560525aec
duration: 70min
completed: 2026-12-11
---

# Phase 662 Plan 08: v99 harness re-gate

**The five v99 harness adapters were re-judged against their own frozen bases in one recorded, HF-sync-off batch: 0.8B, 2B, 4B and 9B pass, 27B fails on a Holm-significant agent_episodes regression, exactly as Spike S3 predicted, and every verdict reproduces from tracked data with one test command.**

## Tasks

| Task | Commit | What |
| ---- | ------ | ---- |
| 1a | 3c5cc8ca3 | `scripts/mens/regate-v99-harness.vox` (checked with `vox check`) |
| 1b | 0d89269c9 | five receipts and `batch.v1.json` |
| 2 | 96bac8e1c | `v99_regate_tests.rs` (reproduction, Spike S3 table, lint, gate-status, batch, no home paths, mutation proof) |
| 3 | 560525aec | postmortem doc and its drift test |

## Measured results (policy commit 5153769fd, old prompt layout, scorer commit unrecorded)

| Size | Exit | Verdict | harness_combined gains / losses | p | Base to adapter (of 200) | Side-suite finding |
|---|---|---|---|---|---|---|
| 0.8B | 0 | PASS | 73 / 7 | 5.8e-15 | 22 to 88 | none significant against it |
| 2B | 0 | PASS | 53 / 20 | 1.4e-4 | 83 to 116 | agent_episodes 14 / 14 |
| 4B | 0 | PASS | 31 / 13 | 0.0096 | 116 to 134 | none |
| 9B | 0 | PASS | 34 / 12 | 0.0016 | 125 to 147 | none |
| 27B | 1 | FAIL | 20 / 30 | 0.2026 (not significant) | 157 to 147 | agent_episodes 3 / 21, p = 2.8e-4, Holm-significant (65/72 to 47/72) |

Design power is 0.861 for every size (fixed design discordance 0.30). Observed-discordance power
(information only): 0.738, 0.780, 0.953, 0.943, 0.922. Every receipt carries
`prompt_layout: legacy`, `outputs_commit: "unrecorded"`, `training_data_scanned: 0`,
`adapter_sha256_verified: true`, and the label "<verdict>, old prompt layout". The batch exit code
is 0 (all five exits equal the expected 0, 0, 0, 0, 1). The 27B receipt has two failing gate rows
(primary `harness_combined`, diagnostic `agent_episodes`).

All three cross-check figures hold: 4B 31/13 p = 0.0096, 27B `harness_combined` 20/30 not
significant, 27B `agent_episodes` 65/72 to 47/72. Spike S3 matches for all five sizes (every
primary and side-suite gains and losses, and every primary base and adapter pass count) in
`v99_regate_tests`.

## Verification

- `cargo nextest run -p vox-ml-cli v99_regate`: 10 run, 10 passed (nine in `v99_regate_tests`, plus the plan 01 tracer `v99_regate_tracer_4b`).
- `cargo nextest run -p vox-ml-cli eval_gate`: 130 run, 130 passed. This includes `run_gate::tests::receipt_v2` and four other tests that failed in 662-01 to 662-06 for the missing held-out suites; with `vuv_v2_bench`, `vox_arch_rust_bench` and `polyglot_ui_interop_bench` present they pass.
- `target/debug/vox check scripts/mens/regate-v99-harness.vox`: passed. Real run: exit 0, five lines, record written.
- Scoped doc lint (`vox-doc-pipeline --lint-only`, path relative to `docs/src`): no hard errors.
- Acceptance greps: no `<macos-home>/` in `contracts/reports/mens/v99-regate` or the doc; `jq -e '.hf_sync == false and ([.runs[].exit_code] == [0,0,0,0,1])'` on the batch record is true.
- The batch did not rewrite any root `gate_receipt.json` (`cmp` of each staged copy against its source: identical). Nothing was written under the main checkout.
- `lint_receipt` (previously uncalled) returns no problems for all five tracked receipts.

## Mutation proofs (marker confirmed present, expected failure seen, file restored, marker count 0 after)

- A flipped agent_episodes answer in a 27B copy (a failed item made passed): the reproduction comparison reports a difference in `inputs.suites` and the relative block, and `collect_rows` turns that copy from `failed` to `needs_re_gate` naming `agent_episodes` (both asserted by `a_flipped_agent_episodes_answer_breaks_reproduction_and_stales_the_receipt`).
- The comparison itself disabled (`inputs.suites`, `relative` and gate-row comparisons stubbed): that same test fails, so the comparison cannot pass vacuously.
- One table cell edited in the postmortem (`73 / 7` to `74 / 7`): `v99_regate_postmortem_table_matches_receipts` fails; restored, passes.

## Deviations from Plan

**1. [Rule 3 - blocking] Tracked reports are not byte-identical to the source runs.** Plan 04 made the absolute repo prefix in each suite report's `inputs` path relative. The script therefore checks the tracked report against the source with the repo path prefix stripped (`sed`, derived from `VOX_V99_RUNS_SRC`), and the item data was confirmed identical for all 35 reports. The plan's literal `cmp` would have refused every size.

**2. [Rule 3 - blocking] A third held-out data directory was missing from the worktree.** With `vox_arch_rust_bench` present the leakage firewall next stopped at `mens/data/polyglot_ui_interop_bench/items.v1.jsonl`, so the first batch run read INCONCLUSIVE (leakage turns PASS into INCONCLUSIVE). I copied that gitignored directory in from the main checkout (read-only on the source; the copy is ignored by `*.jsonl` and was never staged). The batch was then rerun from a clean staging dir; the committed receipts come from that run. No gate, policy or threshold was touched. Without those files the real CLI reads INCONCLUSIVE for every size.

**3. [Rule 1 - reproduction] Reproduction compares judged content, not the scorer-comparison note.** The first reproduction attempt differed only in one reason line: the batch staged the six untracked `*.ckpt.jsonl` files, whose headers carry a scorer id, so it compared six suites and noted only `harness_combined` as unrecorded; a tracked-data rerun has no checkpoints and notes all seven. The note is provenance, so `differences()` drops it from both sides. Verdict, power, counts, p, role, Holm flags and every bound hash are still compared.

**4. Script commit amended before the receipts commit.** The `cmp` fix (deviation 1) was folded into the unpushed script commit so it precedes the receipts, as the plan requires.

**5. Script syntax.** Vox rejects `!=`/`==` (canonical `isnt`/`is`), a leading `+` on a continuation line, `to` as an identifier, and `json.quote`/`json.render` (it is `std.json.*`); the script was adjusted until `vox check` passed. The batch record text is assembled by concatenation, parsed, and rendered once.

## Known limits (reported, not fixed)

- Receipts' `training_data_scanned` is 0 for all five: the training files named by the manifests are absent from this checkout, so training-to-held-out leakage was not re-verified. The postmortem says so.
- A leakage failure message embeds an absolute path (seen in the INCONCLUSIVE first run). The script refuses to track such a receipt; a passing leakage row has no path. Receipt-writer sanitising of failure messages is a carry-over.
- `catalog::tests::test_huggingface_catalog_known_models_modern` (live Hugging Face listing) remains failing and unrelated; it is not in the `eval_gate` filter.

## Known stubs

None.

## Carry-overs

- Phase 663: re-run the harness adapters under the training-format prompt layout (the 27B agent_episodes drop may be partly a prompt artefact); the frozen bases are labelled `legacy` and the gate refuses cross-layout pairs.
- The `INITIAL_LADDER` hard-coding in `MensTrainingView.tsx` remains (phase 663).
- Rust: no adapter re-gated here; the rust primary (80 items) cannot PASS until `rust_bench` is enlarged.
- Sanitise absolute paths inside leakage failure messages before they are written to a receipt.

## Threat model

T-662-22: the source runs were only read (copy, `cp -p`, read-only symlink to weights); the main checkout shows no change. T-662-23: no `<macos-home>/` in any tracked output; enforced by the script and by a test. T-662-24: one batch record with policy commit, argv and exit codes; verdicts reproduce by test; expectations were not edited. No packages installed, no HF upload.

## Self-Check: PASSED

Commits 3c5cc8ca3, 0d89269c9, 96bac8e1c and 560525aec are ancestors of HEAD; the script, five receipts, `batch.v1.json`, `v99_regate_tests.rs` and the findings doc exist.
