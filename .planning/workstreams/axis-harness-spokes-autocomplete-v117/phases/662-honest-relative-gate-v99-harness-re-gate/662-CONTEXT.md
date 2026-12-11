# Phase 662: Honest Relative Gate & v99 Harness Re-Gate - Context

**Gathered:** 2026-12-11
**Status:** Ready for planning

<domain>
## Phase Boundary

Replace the per-size absolute-floor spoke gates with one gate that judges each adapter against its own frozen base on the same items, yields PASS / FAIL / INCONCLUSIVE with exact power, binds receipts to their inputs, and re-judges the five v99 harness adapters. No training.

</domain>

<decisions>
## Implementation Decisions

### Gate numbers (pre-registered; commit before any receipt they judge, never tune afterwards)
- Primary suite: two-sided exact McNemar against base, alpha 0.05; requires at least 80% power to detect a +0.12 gain, else INCONCLUSIVE.
- Guard suites with n >= 100: non-inferiority (`paired_ni`) with margin 0.10.
- Suites with n < 100: diagnostic only, with a Holm-corrected regression screen.

### Verdict rules
- PASS = primary significantly better AND no guard suite fails non-inferiority AND no Holm-significant regression.
- FAIL = primary significantly worse OR any side suite shows a significant drop (the 27B agent_episodes drop 65/72 -> 47/72 must FAIL it).
- Otherwise INCONCLUSIVE, which never counts as PASS.
- Absolute usability scores are reported but do not affect the verdict.

### Stale, failing or inconclusive adapters
- Serve, plugin catalog and Axis keep using them but show a clear warning.
- Block Hugging Face publication and any new registration as a candidate until PASS.
- This includes the already-registered v98 4B context_condense candidate: warn, do not remove it.

### Re-judging the v99 harness adapters
- Re-gate from the saved per-item answers (no GPU, no re-inference). Receipts record that outputs came from the earlier scorer commit.
- One recorded batch, HF sync off (`--no-hf-sync`).

### Claude's Discretion
Policy file schema, linter wiring, `gate-status` output format, where the gate math lives inside the existing crates.

</decisions>

<code_context>
## Existing Code Insights

### Reusable Assets
- `vox_eval` corpus_stats / paired_ni / suite_report / gate_state; `crates/vox-ml-cli/src/commands/mens/eval_gate/{policy,check_run,run_gate}.rs`; `crates/vox-populi/src/mens/gate_policy.rs`.

### Established Patterns
- Spoke profiles in `mens/config/domain-profiles.yaml`; policies `mens/config/eval-gates-*.yaml`.

### Integration Points
- `vox mens serve`, the plugin catalog, the Axis `mens` view (`MensTrainingView.tsx` has a hard-coded `INITIAL_LADDER`; full fix is Phase 663). Do not grow `check_run.rs`, `eval_spoke.rs` or `MensTrainingView.tsx`.

### Workspace
- This work runs in the worktree `/Users/brbrainerd/dev/vox-wt-v117` on branch `feat/v117-harness-gates`.
- The v99 run directories (`mens/runs/v99-harness-v2-*`, `mens/runs/v99_baselines/`) are gitignored and exist only in `/Users/brbrainerd/dev/vox`. Read them there; never write to that checkout.
- Another session has uncommitted edits in `/Users/brbrainerd/dev/vox` to `eval_spoke.rs` and `eval_harness_suites.rs`. Keep changes to those two files minimal to limit later merge conflicts.

</code_context>

<specifics>
## Specific Ideas

Cross-check figures from the item files: 4B 31 gains / 13 losses (p = 0.0096); 27B harness_combined 20/30 not significant.

</specifics>

<deferred>
## Deferred Ideas

None.

</deferred>
