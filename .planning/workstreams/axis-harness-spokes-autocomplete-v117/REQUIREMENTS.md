# Requirements: Vox — v11.7 Axis Harness: Honest Spoke Gates, Local-First Prediction & Any-Environment Spokes

**Defined:** 2026-12-11
**Core Value:** Every MENS spoke verdict is honest and reproducible (relative to its own base, hash-bound, never tuned after the fact), Axis predicts the user's next message locally, and the harness gains the spokes it needs to work in any development environment, with three diagnosed attempts per spoke cell before giving up.
**Sources:** MILESTONE-CONTEXT.md (user decisions and harness-failure evidence), research/SUMMARY.md.
**Already shipped (not requirements):** token streaming in `vox mens serve` (SSE with client-disconnect cancellation) and `/metrics` with time to first token, commit 273e15da6. Prediction work builds on it.

## v1 Requirements

### Gate honesty (no training)

- [x] **GATE-01**: Each spoke's gate policy resolves from `mens/config/domain-profiles.yaml` plus the adapter's recorded base pin only; a missing base pin fails closed, and the per-size YAMLs, `TRAINED_SPOKE_POLICIES` and path heuristics are gone.
- [x] **GATE-02**: The gate judges the adapter against its frozen base on the same items: paired exact McNemar on the primary suite, non-inferiority (`paired_ni`, margin in the policy) on guard suites, and Holm-corrected regression screens on small diagnostic suites.
- [x] **GATE-03**: The verdict is PASS, FAIL or INCONCLUSIVE, printed with the exact power to detect the pre-registered effect; low power yields INCONCLUSIVE, never PASS.
- [x] **GATE-04**: A policy linter rejects floors of 0.0, floors below base, disabled tests (`max_mcnemar_p >= 1`), and any policy committed after a receipt it judges.
- [x] **GATE-05**: Frozen base baselines are tracked in `contracts/mens/frozen-baselines/` (decision D-2), and every receipt hash-binds policy, suites, adapter, base, decode settings and scorer commit; any mismatch marks the receipt `needs_re_gate`.
- [x] **GATE-06**: `vox mens gate-status [--write]` reports every spoke cell's verdict and staleness without a GPU, and serve, the plugin catalog and the Axis GUI flag adapters whose receipt is stale or failing.
- [x] **GATE-07**: A base-vs-base null control returns no difference, proving the gate does not fire on identical models.
- [x] **GATE-08**: The five v99 harness adapters (0.8B, 2B, 4B, 9B, 27B) are re-gated in one recorded batch under the new gate with HF sync off, and a postmortem generated from those receipts states each size's result.

### Attempt ledger & scorecard

- [x] **LEDG-01**: `vox mens attempt record|status` records each training attempt per spoke cell (spoke × size) with its receipt and a diagnosis class: gate/bookkeeping, data, hyperparameters or capacity limit.
- [x] **LEDG-02**: The ledger refuses a fourth attempt on a cell and any attempt after a capacity-limit diagnosis, and requires each new attempt's manifest to change the diagnosed cause.
- [x] **LEDG-03**: A re-gate of an existing adapter, and a capped or incomplete run, are logged but do not consume an attempt (decision D-1).
- [x] **LEDG-04**: Training preflight marks capped runs incomplete and reports over-length/truncation counts and LoRA scale against sibling sizes before an attempt counts.
- [x] **LEDG-05**: The harness cells are seeded from the GATE-08 re-gate, including a 27B diagnosis (steps, alpha, seq_len) and a 4B seq 1536 vs 1024 comparison.
- [x] **LEDG-06**: The Axis `mens` view shows a scorecard derived from the ledger and receipts in place of the hard-coded "TRAINED + GATED" ladder, covered by a Playwright stepper spec.

### Prediction engine

- [x] **PRED-01**: Axis requests predictions of kind `next_prompt`, `live_ghost` or `reply_chips` through `SelectionIntent::chat_predict()` and `vox_actor_runtime::llm`, exposed as MCP `vox_predict_complete` and a Tauri command.
- [x] **PRED-02**: Predictions run on a local model by default, at a latency tier (`local-live`, `local-turn-end` or `off`) chosen from a measured time-to-first-token self-benchmark.
- [x] **PRED-03**: Cloud fallback runs only when `predict.cloud_fallback` is on (default off, separate from chat cloud consent), sends only the redacted last turn, and never sends terminal or shell history or credential prompts; an egress test enforces this.
- [x] **PRED-04**: A newer prediction request cancels the in-flight one in the UI and the backend, and repeated requests within a turn reuse a per-turn memo and the prefix cache (multi-token 256-tok client disconnect increments `stop_cancelled`; single-line `<50ms` completions hit `eos` before socket drop).
- [x] **PRED-05**: Prediction telemetry records counts and latencies only (shown, accepted, dismissed), never text.
- [x] **PRED-06**: Prediction quality is measured offline on a frozen set before any prediction kind is shown in the UI (`D-664-floor`: 15pp margin over echo baseline required for default-ON in Phase 665 UI).

### Prediction UI

- [ ] **UI-01**: Ghost-text primitives are extracted from the Scriptorium terminal editor into shared components with terminal behavior unchanged, proven by its Playwright spec.
- [ ] **UI-02**: After each agent turn the chat composer shows a greyed next-prompt suggestion that Tab or Right-arrow fills; it is never sent automatically and Enter never accepts it.
- [ ] **UI-03**: When the agent asks a structured question, reply chips appear (rule-derived first, model-derived second); clicking one fills the composer without sending.
- [ ] **UI-04**: Live ghost text completes the message being typed using local inference only, with one ghost slot (popover over rule ghost over model ghost), an IME composition guard and debounce.
- [ ] **UI-05**: Suggestions back off after repeated dismissals, each kind has its own toggle, and a badge shows whether a suggestion came from a local or cloud model.
- [ ] **UI-06**: Playwright stepper specs with screenshots cover next-prompt, chips and live ghost.

### Predict spoke

- [ ] **PSPK-01**: The `predict` profile, mix and frozen suites exist, with a pre-registered acceptance proxy, session-hash train/test splits and a semantic leakage check.
- [ ] **PSPK-02**: One 0.8B adapter serves all three prediction kinds, abstains below p = 0.25, and passes both the relative gate and a separate latency gate.
- [ ] **PSPK-03**: Predict training runs through the attempt ledger.

### Shell & environment spoke

- [ ] **SHELL-01**: One parser-based shell safety classifier replaces `classify_shell_safety_floor`, with obfuscation fixtures (including Windows forms) and a mutation proof.
- [ ] **SHELL-02**: `shell_env_bench` scores by execution (OS × shell, two golds, differential execution, refusal items) in a hermetic scratch directory with process-group kill and a 3x determinism check.
- [ ] **SHELL-03**: Linux cells grade on the PR gate and macOS/Windows cells nightly; no OS is reported as supported without a nightly receipt.
- [ ] **SHELL-04**: Base baselines are recorded before training, the spoke trains through the ledger, and `agent-shell-fluency-eval-design-2026.md` is updated to reflect that shell is now a spoke.

### Polyglot code spoke

- [ ] **POLY-01**: `polyglot_code_bench` covers TypeScript, Python and Go (pooled n≈200) with per-language guard suites, a private held-out split and a perturbation canary.
- [ ] **POLY-02**: MultiPL-E and Aider polyglot results are reported but never gate.
- [ ] **POLY-03**: The orphaned `ui-interop` / "polyglot" naming is reconciled so "polyglot" means one thing.
- [ ] **POLY-04**: The polyglot spoke trains through the ledger and is judged by the relative gate.

### Router spoke

- [ ] **ROUTE-01**: Axis logs routing decisions under flag-gated randomized exploration, recording each decision's propensity, starting before the router is trained (decision D-4).
- [ ] **ROUTE-02**: A label-logit classifier on the 0.8B base fills `SelectionIntent` fields and never picks a model id.
- [ ] **ROUTE-03**: On a time- and pool-split held-out set the router beats `classify_task_category`, `classify_tier`, `score_conversational_turn_across_spokes`, Best-Single and Random on end-to-end quality at equal or lower cost, with regret against Oracle reported.
- [ ] **ROUTE-04**: Router wiring sits behind a flag and never routes oversight decisions.
- [ ] **ROUTE-05**: The router suite is labelled from adjudicated items plus the ROUTE-01 exploration logs, and router training runs through the attempt ledger.

## Decisions (user, 2026-12-11)

- **D-1 (LEDG-03):** Re-gates of existing adapters and capped/incomplete runs do not consume any of a cell's 3 attempts. Only completed training runs do. A re-gate changes no weights, and a capped run never finished.
- **D-2 (GATE-05):** Frozen base baselines are tracked in git under `contracts/mens/frozen-baselines/` (~1.5 MB), reviewed in PRs and usable offline, not in an HF dataset.
- **D-3 (scope):** Harness cells are diagnosed (LEDG-05) but not required to be retrained to PASS this milestone; any harness retrain still goes through the ledger.
- **D-4 (ROUTE-01):** Router exploration logging starts early, in Phase 666, so data has accumulated by Phase 669.
- **D-664-floor (PRED-06 / UI):** A 15pp margin over the echo baseline is required for any prediction kind to be default-ON in Phase 665 UI (`reply_chips` passes at +26.7pp; `next_prompt` and `live_ghost` at +6.7pp stay off by default).

## Future Requirements

- Editor fill-in-the-middle completion (`SelectionIntent::ide_autocomplete()` stays reserved for it).
- Online RL for prediction abstention.
- Partial-accept keys (word-by-word) for ghost text.
- A full Windows `cmd` CI matrix for the shell spoke.
- Terminal-Bench and SWE-bench Multilingual as gates (report-only until contamination is ruled out).

## Out of Scope

| Item | Reason |
|---|---|
| Enter accepting a suggestion | Sends messages the user did not write. |
| Auto-accepting reply chips | Same; chips only fill the composer. |
| Cloud prediction on by default | Keystrokes would leave the machine without consent. |
| One blended polyglot score | Hides a regression in one language behind gains in another. |
| Gating on contaminated public benchmarks | Pass rates would measure memorization. |
| A single composite "spoke health" number | Collapses tri-state verdicts back into fake-green. |
| Editing a gate policy after seeing its receipts | Post-hoc fitting; changes need a new policy version and new receipts. |

## Traceability

| Requirement | Phase | Status |
|-------------|-------|--------|
| GATE-01 | Phase 662 | Complete |
| GATE-02 | Phase 662 | Complete |
| GATE-03 | Phase 662 | Complete |
| GATE-04 | Phase 662 | Complete |
| GATE-05 | Phase 662 | Complete |
| GATE-06 | Phase 662 | Complete |
| GATE-07 | Phase 662 | Complete |
| GATE-08 | Phase 662 | Complete |
| LEDG-01 | Phase 663 | Complete |
| LEDG-02 | Phase 663 | Complete |
| LEDG-03 | Phase 663 | Complete |
| LEDG-04 | Phase 663 | Complete |
| LEDG-05 | Phase 663 | Complete |
| LEDG-06 | Phase 663 | Complete |
| PRED-01 | Phase 664 | Complete |
| PRED-02 | Phase 664 | Complete |
| PRED-03 | Phase 664 | Complete |
| PRED-04 | Phase 664 | Complete |
| PRED-05 | Phase 664 | Complete |
| PRED-06 | Phase 664 | Complete |
| UI-01 | Phase 665 | Pending |
| UI-02 | Phase 665 | Pending |
| UI-03 | Phase 665 | Pending |
| UI-04 | Phase 665 | Pending |
| UI-05 | Phase 665 | Pending |
| UI-06 | Phase 665 | Pending |
| PSPK-01 | Phase 666 | Pending |
| PSPK-02 | Phase 666 | Pending |
| PSPK-03 | Phase 666 | Pending |
| SHELL-01 | Phase 667 | Pending |
| SHELL-02 | Phase 667 | Pending |
| SHELL-03 | Phase 667 | Pending |
| SHELL-04 | Phase 667 | Pending |
| POLY-01 | Phase 668 | Pending |
| POLY-02 | Phase 668 | Pending |
| POLY-03 | Phase 668 | Pending |
| POLY-04 | Phase 668 | Pending |
| ROUTE-01 | Phase 666 | Pending |
| ROUTE-02 | Phase 669 | Pending |
| ROUTE-03 | Phase 669 | Pending |
| ROUTE-04 | Phase 669 | Pending |
| ROUTE-05 | Phase 669 | Pending |

**Coverage:** 42/42 v1 requirements mapped to exactly one phase (662-669); 0 orphans, 0 duplicates.

Notes:
- PSPK-02, SHELL-04, POLY-04 and ROUTE-02..05 depend on a gate PASS. A cell abandoned under the give-up rule (3 diagnosed attempts or a capacity-limit diagnosis) closes its requirement as "Abandoned (receipts attached)", not "Complete".
- The ROUTE requirements do not state "trains through the ledger"; Phase 669 applies it through LEDG-01/02 and the milestone give-up rule.
- PRED-06 (Phase 664) and PSPK-01 (Phase 666) should share one sealed prediction set family.

---
*Requirements defined: 2026-12-11*
*Traceability filled by roadmap: 2026-12-11*
