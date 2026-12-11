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

### Decisions after research (user, 2026-12-11)
- Power rule: fixed `design_discordance: 0.30` in the policy (power 0.861 for +0.12 at n=200), not each run's observed rate. The policy must state that the v99 results were already seen when this value was chosen.
- Prompt layout: re-gate from saved answers; receipts and postmortem label the verdicts "old prompt layout", and the gate refuses to pair runs across layouts. Re-running under the new layout is a Phase 663 diagnosis step, after the other session's change lands.

### Research corrections (see 662-RESEARCH.md)
- Write the new gate result to `gate_receipt.harness.json` only: a failing root `gate_receipt.json` makes serve/catalog/GUI refuse the run, which contradicts "keep using, but warn".
- No scorer commit exists in the v99 outputs: record it as unrecorded, never invent one.
- The harness spoke has no side suite with n >= 100: all six are Holm-screened diagnostics.
- "Plugin catalog" means `MensCatalog` (the plugin catalog lists no adapters); the v98 4B candidate warning belongs there.

### Decision after plan check (user, 2026-12-11)
- Rust is gated like harness: relative to its frozen base (same verdict rules and design_discordance). With 80 primary items it cannot reach 80% power, so it can FAIL but reads INCONCLUSIVE rather than PASS until the suite is enlarged. A v113-shaped run (30/80 vs base 32/80) must never read passed.
- Only the retired harness policy paths may downgrade an old failed root receipt from block to warn, and only for failing `suite.*` rows; rust, unknown policies and leakage failures stay blocking.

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
