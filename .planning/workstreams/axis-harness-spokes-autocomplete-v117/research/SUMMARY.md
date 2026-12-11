# Project Research Summary

**Project:** Vox, milestone v11.7 (Axis Harness: Honest Spoke Gates, Local-First Prediction, Any-Environment Spokes)
**Workstream:** `axis-harness-spokes-autocomplete-v117` (phases start at 662; v11.6 phases 650-661 untouched)
**Researched:** 2026-12-11
**Confidence:** MEDIUM-HIGH. Repo facts HIGH; prediction latency and external benchmark details MEDIUM or LOW.

User decisions in MILESTONE-CONTEXT.md take precedence over every research recommendation.

## Executive Summary

The v9.9 harness spoke did not fail the way the recorded verdicts say.
- 0.8B, 2B, 4B and 9B were judged against `eval-gates-harness-v98.yaml`, whose absolute floors equal the 4B base's numbers. A 0.8B adapter that quadrupled its base (0.110 -> 0.440, 73 gains vs 7 losses) could never pass it.
- The size-calibrated v99 policies and the size-aware resolver landed afterwards; the runs were never re-gated.
- The v99 policies are too loose to be the fix: floors of 0.0, floors below base, `max_mcnemar_p: 1.01` as an "off" switch.
- The only real regression is 27B `agent_episodes` (65/72 -> 47/72). That run is confounded: capped at 44 optimizer steps of 2 configured epochs, LoRA alpha 8 vs 16, seq_len 1024.
- 27B `harness_combined` (gains 20 / losses 30) is NOT significant (two-sided exact p≈0.20). 4B (31/13) has p = 0.0096.

Recommended approach, no new runtime dependencies:
- **Gate:** one size-agnostic relative-to-base gate in `vox-eval`, tri-state verdict (PASS / FAIL / INCONCLUSIVE). Primary suite: paired exact McNemar. Guard suites: non-inferiority (`paired_ni`). Small suites: diagnostic only with Holm regression screens. Absolute usability floor reported separately. Replaces the five per-size policies and all path heuristics.
- **Receipts:** policy resolves only from `domain-profiles.yaml` plus the adapter's recorded base pin; hash-bound receipt inputs; baselines tracked under `contracts/`.
- On top: per-cell attempt ledger enforcing the 3-diagnosed-attempts rule; derived scorecard; prediction engine copying `compaction_condense.rs` (bounded call, privacy check, deterministic fallback); new spokes Predict, Shell-env, Polyglot, Router as config + frozen suite + scorer on the existing rail.

Build order (user-fixed): gate honesty first (no training) -> attempt ledger + scorecard -> prediction engine/UI (parallel with the ledger) -> Predict spoke -> Shell-env and Polyglot -> Router last.

## Reconciliations and Open Decisions

| Topic | Conflict | Resolution |
|---|---|---|
| Intent name | `chat_prediction()` vs `chat_predict()` | **`SelectionIntent::chat_predict()`** with `caller_hint: "chat-predict"`; registry keys `"predict"`, `"router"` via a generic `required_param`. No new `SpokeKind` members. `ide_autocomplete()` stays for deferred editor FIM. |
| Does a gate-bookkeeping re-gate consume an attempt? | Research says no; milestone text says "3 diagnosed attempts" | **OPEN — user decision.** Recommended: `re_gate` records and `capped`/incomplete runs do not consume attempts. Build as one flag. |
| 27B result | "27B regressed" | Split: harness_combined not significant (p≈0.20); agent_episodes is the regression; run confounded, not a capacity verdict. |
| 4B p-value | ≈0.013 quoted | **0.0096** (31/13 two-sided exact). Recompute every figure from item files. |
| Re-gate vs no post-hoc tuning | v2 policy + re-gate vs "editing after seeing receipts is fitting" | Define v2 once from the pre-registered design, commit before any receipt it judges, re-gate all adapters in one recorded batch, never edit after (changes = new policy version + new receipts). Replace `1.01` with `role: diagnostic`. |
| Live-ghost latency | 150 ms vs 250/500 ms vs debounce 150-250 ms | Runtime-measured eligibility tier (`local-live` / `local-turn-end` / `off`); thresholds from Spike S1. |
| Fallback privacy | local-only vs opt-in cloud | Live ghost local-only always. Next-prompt and chips may use cheapest cloud only with `predict.cloud_fallback` (default OFF, separate from chat cloud consent), redacted last turn only, never terminal/shell history/credential prompts, local/cloud badge. |
| OS grading | per-OS runners vs Linux PR + nightly | Linux on PR gate; macOS/Windows nightly plus advisory on shell-spoke PRs; no OS "supported" without a nightly receipt. |
| Shell spoke identity | `agent-shell-fluency-eval-design-2026.md` says shell is not a spoke | User decision overrides. Profile `shell-env` mapped onto `StructuredShell`; reuse the doc's exit-code + structural-assertion method; update doc status when it lands. |
| Polyglot naming | "polyglot" means UI-framework migration today | Bench `polyglot_code_bench`; reconcile orphaned `ui-interop` naming. |
| Router baseline | rule router vs heuristics vs feedback loop | Must beat `classify_task_category`, `classify_tier`, `score_conversational_turn_across_spokes` on end-to-end quality at ≤ cost, and Best-Single/Random; regret vs Oracle reported. Labels from adjudicated items + randomized exploration with propensities. Fills `SelectionIntent` fields, never picks a model id. |
| Frozen baselines location | `mens/runs/` gitignored | **OPEN (user-authorized).** Recommended tracked `contracts/mens/frozen-baselines/` (~1.5 MB). Alternative: HF dataset. |

Further plan-time items: whether `vox-orchestrator` can call `vox-populi::spoke_gate_rows` without a new crate edge (else hash/mtime staleness); which spoke-gate schema the HF publisher stages; whether Loquela's textarea can host the ghost overlay.

## Key Findings

### Recommended Stack
Zero new runtime dependencies. Three code pieces: gate math in `vox-eval`; token streaming in the serve worker (`vox mens serve` SSE route removed 2026-09-11, worker never fed `stream_tx`); a generalized polyglot/shell executor from `rust_bench.rs` (add process-group / Job Object tree kill). Predict and Router base: candle + Qwen3.5-0.8B + LoRA (Router via single-forward label-logit `score_labels`). Only LLM seam: `models::select` + `vox_actor_runtime::llm`. UI: overlay-span ghost text, debounce + `AbortController`, no editor libraries. Optional: oMLX if S1 shows candle Metal over budget; MultiPL-E report-only. Measured decode on M5 Max: 0.8B 94 tok/s, 2B 61, 4B ~30, 9B ~18-23; no TTFT/prefill measured. Prefix cache has 2 slots.

Power (exact): 80% power for +0.12 needs n≈102; +0.20 n≈61; +0.08 n≈153. NI at margin 0.10: n=200 ≈0.74-0.89 power, n=400 ≈0.96-0.99. Suites of n=20-36 cannot certify anything (n=24, +0.20 effect ≈0.28 power).

### Expected Features
- **Must:** honest re-gate + policy linter (rejects floors below base, 0.0 floors, disabled tests); attempt ledger and scorecard; next-prompt suggestion (Tab/Right-arrow fills, never sends; back-off; toggles; local telemetry); structured-ask reply chips first (no model).
- **Should:** live ghost (local-only); Predict adapter with abstain threshold p ≥ 0.25 (Cursor reward +0.75/-0.25); shell-env spoke with execution-scored matrix suite; polyglot (TS, Python, Go); router from existing per-item outcome matrices; cloud-fallback consent flow.
- **Defer:** online RL for abstention; partial-accept keys; editor FIM; full Windows/cmd CI matrix; Terminal-Bench / SWE-bench Multilingual as gates.
- **Anti-features:** Enter submitting a suggestion; auto-accepting chips; default-on cloud keystrokes; blended polyglot score; gating on contaminated public benches; a single composite "spoke health" number.
- Accept-rate expectations: smart-reply uptake ~6-10%, so targets in single digits to low teens.

### Architecture Approach
Gate selection spans five disagreeing places (`TRAINED_SPOKE_POLICIES`, `domain-profiles.yaml`, `resolve_spoke_policy_rel`, `detect_run_size_slug`, `--policy`). The control is whatever `.base.json` sits in the run dir; receipts record empty `inputs.suites`; `mens/runs/` is gitignored; staleness is computed but never enforced by serve, catalog or GUI. `MensTrainingView.tsx` has a hard-coded `INITIAL_LADDER` reading "TRAINED + GATED 96%" (possible fake-green).

Components:
1. Gate core: `vox-eval` + `eval_gate/check_relative.rs`; shrunken resolver failing closed on missing base pin; GPU-free `vox mens gate-status [--write]`.
2. Attempt ledger: `vox-eval::attempt_ledger`; per-cell JSON under `contracts/reports/mens/spoke-attempts/<spoke>.<size>.v1.json`; `vox mens attempt record|status`; derived scorecard (`mens_spoke_cells`, `MensSpokeScorecard.tsx` in the `mens` view). Do not reuse the name `mens-spoke-scorecard.v1.json`.
3. Prediction: Loquela composer -> Tauri `predict_complete` -> MCP `vox_predict_complete` -> `select` -> `llm_chat`; kinds `next_prompt`, `live_ghost`, `reply_chips`; latest-wins cancellation at UI (seq-id) and backend; per-turn memo + prefix cache; counts-only telemetry.
4. Shared ghost primitives (`GhostTextOverlay`, `useGhostRequest`, `isGhostAcceptKey`) extracted from Scriptorium first, then reused by Loquela.
5. New spokes = profile + mix + frozen tracked suite + relative policy + scorer: `predict`, `shell-env`, `polyglot`, `router`.

No new crates; do not grow `select.rs` (1737), `check_run.rs` (887), `eval_spoke.rs` (1787), `Loquela.tsx` (2153), `MensTrainingView.tsx` (2849).

### Critical Pitfalls
1. **Post-hoc policy tuning:** v98 floors were copied from the 4B base to the digit; v99 = base − 5 pp (~1.2 items on 24). Commit policy before any receipt it judges; re-gate once; never edit after.
2. **Small suites and multiplicity:** need ≥6/0 split on 24 items for p=0.031; seven uncorrected suites ≈30% false alarm. One primary hypothesis, NI guards, small suites diagnostic or grown to ~100-130 items, INCONCLUSIVE does not burn attempts.
3. **Format-learning as capability:** base 0/20 condense at four sizes (76% truncation at 4B). Split format-valid from conditional-correct; format-matched base arm; execution-score shell and polyglot.
4. **Stale receipts and binary skew:** receipts from three commits; installed `vox-ml-cli` ≠ checkout. Pin policy, suite, adapter, base, decode, scorer-commit hashes; mismatch = `needs_re_gate`; fresh binary via build broker.
5. **Training snafus and gamed retries:** four of five v99 runs `capped:true`; 27B 44 steps at alpha 8; `skip_curriculum` 0 -> ~239 at seq 1024 unexplained. Training preflight, capped = `incomplete`, cell-keyed ledger, single-variable manifest diffs, sealed-suite confirmation.
6. **Prediction privacy/latency/keys:** default-off cloud enforced in engine + egress test; 150-250 ms debounce with cancellation; one ghost slot (popover > rule ghost > model ghost); `isComposing` guard; Tab only when a ghost is visible.
7. **Shell safety:** `classify_shell_safety_floor` is a 9-string substring list, over- and under-blocks, no Windows forms. One parser-based classifier as SSOT, obfuscation fixtures, mutation proof, hermetic scratch dir, canary diff, process-group kill, 3x determinism.
8. **Router feedback loop:** randomized exploration with propensities before training; time/pool-split held-out; decay in bandit stats; never route oversight decisions with the learned router. A decomposed tool-selection spoke already lost 36 pp in v9.7.
9. **Contamination beyond n-gram:** training slices mirror suite names; condense items quote project history; Rust 4B has had 11+ attempts on one 80-item suite (~24% spurious-pass chance).

## Implications for Roadmap

- **662 Gate Honesty Core (no training):** single resolver; tracked frozen baselines; hash-bound receipts; `SuiteGate` roles/margins/alpha/min_paired_n/usable floor; policy linter; computed exact power; tri-state verdict; base-vs-base null control; `gate-status`; enforcement in serve/catalog/GUI; one-batch re-gate of five v99 harness runs with HF sync off; receipt-generated postmortem. Spike S3.
- **663 Attempt Ledger & Scorecard:** ledger engine + CLI; training preflight (capped = incomplete, over-length/truncation counters, LoRA-scale check); seeded harness cells incl. 27B diagnosis and 4B seq 1536 vs 1024; `MensSpokeScorecard.tsx` replacing fake-green ladder; Playwright stepper. Needs the re_gate decision.
- **664 Prediction Engine (parallel with 663):** `chat_predict()` + `required_param`; `vox_predict_complete` MCP + catalog row; Tauri command; serve-worker token streaming with cancellation; TTFT self-benchmark tier; `predict.cloud_fallback`; memo + prefix cache; counts-only telemetry; offline eval + shadow collection. Spikes S1, S2.
- **665 Prediction UI:** extract ghost primitives (behavior-preserving), next-prompt, structured chips, model chips, live ghost (local-only), skip predicate, back-off, toggles, badge, single-slot arbitration, IME guard, Playwright specs. Spike S4.
- **666 Predict Spoke:** profile, mix, frozen suites with pre-registered acceptance proxy, separate latency gate, one adapter / three heads, session-hash splits, semantic leakage check, ledger-governed training.
- **667 Shell & Environment Spoke:** shared executor; parser-based safety SSOT; `shell_env_bench` (os × shell, two golds, differential execution, refusal items); Linux PR / macOS+Windows nightly grading; baselines before training; doc status update.
- **668 Polyglot Code Spoke:** `polyglot_code_bench` TS/Python/Go (pooled n≈200, per-language guards, private held-out, perturbation canary); MultiPL-E/Aider report-only; `ui-interop` naming reconciliation.
- **669 Router Spoke (last):** router suite with heuristic control; label-logit classifier on 0.8B; exploration logging; time/pool-split eval; Best-Single/Random/Oracle regret; flag-gated wiring into `SelectionIntent`.

Research flags: 664 (S1/S2, engine sharing, cache thrash), 666 (data source/volume/licensing, chat-turn sink), 667 (sandbox, dialect parsers, runner cost, Seatbelt), 669 (OPE, exploration logging), 663 (diagnosis rules, re_gate decision). Standard patterns: 662 (cross-check power with an independent oracle), 665, 668.

## Confidence Assessment

| Area | Confidence | Notes |
|---|---|---|
| Stack | HIGH inventory / LOW 150 ms feasibility | No TTFT measurements exist |
| Features | MEDIUM-HIGH | Latency budgets and Predict data volume are inference |
| Architecture | HIGH current state / MEDIUM designs | Designs unprototyped |
| Pitfalls | HIGH repo / MEDIUM external | External studies from search digests |

### Gaps
Prediction latency (S1 on Metal/CUDA/CPU); Predict training data (sink unverified, licensing unreviewed); NI method coverage simulation below margin 0.05 or n 40; small-suite growth budget; 27B/4B diagnosis instrumentation; contamination beyond n-gram; tooling skew; fake-green GUI ladder reachability; hosted macOS/Windows cell feasibility; Terminal-Bench version check.

## Sources
Primary: repo files (`vox-eval` corpus_stats/paired_ni/suite_report/gate_state; `eval_gate/{policy,check_run,run_gate}.rs`; `gate_policy.rs`; `mens/config`; `mens/runs/v99-harness-v2-*`; `models/select.rs`; `compaction_condense.rs`; `vox_actor_runtime::llm`; Scriptorium/Loquela/ChatSurface/MensTrainingView; `rust_bench.rs`), Claude Code interactive-mode docs, Cursor Tab RL post, Copilot metrics docs, Ziegler et al. (arXiv 2205.06537), RouteLLM (arXiv 2406.18665), Terminal-Bench (arXiv 2601.11868), Aider polyglot, LiveCodeBench, SWE-bench Multilingual, own exact McNemar/power/NI computations. Secondary and tertiary sources listed in STACK.md, FEATURES.md and PITFALLS.md.

*Research completed: 2026-12-11. Synthesized by the research synthesizer; persisted by the orchestrator after the subagent's file write was refused.*
