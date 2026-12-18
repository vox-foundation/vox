# Roadmap: Vox

## Overview

The v9.9 harness spoke "failed" mostly because of bookkeeping: four sizes were judged against absolute floors copied from the 4B base, the size-calibrated v99 policies that followed are too loose to trust (floors of 0.0, floors below base, McNemar switched off with `1.01`), and the runs were never re-gated. Only the 27B `agent_episodes` drop is a real regression, and that run was confounded (capped at 44 steps, LoRA alpha 8, seq_len 1024). Milestone v11.7 fixes this in the order the user set on 2026-12-11. First, an honest gate with no training: one relative-to-base, hash-bound, tri-state gate, then one recorded re-gate of the five v99 harness adapters that answers "why did it fail" from receipts. Next, an attempt ledger that enforces three diagnosed attempts per spoke cell, plus an Axis scorecard that replaces the hard-coded green ladder. In parallel with the ledger, a local-first prediction engine (built on the token streaming and `/metrics` already shipped in commit 273e15da6), followed by the chat-composer prediction UI. Then the new spokes: Predict, Shell & environment, Polyglot code, and Router last.

Non-negotiables carried into every phase:
- No spoke is trained before its frozen suite, base baseline and relative policy exist and `gate-status` shows it as `not_run`.
- No gate policy is edited after it has judged a receipt. A change means a new policy version and new receipts.
- Every training attempt goes through the ledger. A cell is abandoned after 3 diagnosed attempts or a capacity-limit diagnosis.
- HF publication happens only when the honest gate passes. Every exploratory gate run uses `--no-hf-sync`.
- Prediction never sends text off the machine unless `predict.cloud_fallback` is on.

## Milestones

- 🚧 **v11.7 Axis Harness: Honest Spoke Gates, Local-First Prediction & Any-Environment Spokes** - Phases 662-669 (in progress)

## Phases

**Phase Numbering:**
- Integer phases (662, 663, ...): Planned milestone work, continuing after the parallel v11.6 workstream's phases 650-661 (untouched)
- Decimal phases (662.1, ...): Urgent insertions (marked with INSERTED)

Decimal phases appear between their surrounding integers in numeric order.

- [x] **Phase 662: Honest Relative Gate & v99 Harness Re-Gate** - One fail-closed, hash-bound, tri-state gate against the adapter's own base; re-gate the five v99 harness adapters and explain each result from receipts (no training)
- [x] **Phase 663: Attempt Ledger, Training Preflight & Spoke Scorecard** - Record, diagnose and cap training attempts at 3 per spoke cell; show the real spoke × size state in Axis
- [x] **Phase 664: Local-First Prediction Engine** - `vox_predict_complete` through `chat_predict()` and the LLM facade, measured latency tier, default-off cloud fallback, cancellation, counts-only telemetry, offline quality first (`D-664-floor`: 15pp margin over echo baseline required for default-ON)
- [x] **Phase 665: Prediction in the Chat Composer** - Shared ghost primitives, next-prompt suggestion, reply chips and local-only live ghost in the Axis composer, never auto-sent (implemented via Wave 2A)
- [ ] **Phase 666: Predict Spoke** - One 0.8B adapter for all three prediction kinds, passing the relative and latency gates or abandoned under the give-up rule
- [ ] **Phase 667: Shell & Environment Spoke** - Parser-based shell safety SSOT and an execution-scored OS × shell bench; train through the ledger
- [ ] **Phase 668: Polyglot Code Spoke** - Execution-scored TypeScript/Python/Go bench with per-language guards; "polyglot" means one thing; train through the ledger
- [ ] **Phase 669: Router Spoke** - A flag-gated 0.8B label-logit router that fills `SelectionIntent` fields and beats today's heuristics at equal or lower cost

## Phase Details

### Phase 662: Honest Relative Gate & v99 Harness Re-Gate

**Goal**: Every spoke verdict judges the adapter against its own frozen base on the same items, is bound to the exact inputs that produced it, and reads PASS, FAIL or INCONCLUSIVE. The user gets a receipt-backed answer for each v99 harness size.
**Depends on**: Nothing (first phase; no training)
**Requirements**: GATE-01, GATE-02, GATE-03, GATE-04, GATE-05, GATE-06, GATE-07, GATE-08
**Success Criteria** (what must be TRUE):
  1. Gating a run that has no recorded base pin fails closed with a message naming the missing pin. `TRAINED_SPOKE_POLICIES`, the five `eval-gates-harness-v99-*.yaml` files and the path heuristics (the `v99-` directory prefix, the presence of `suite_report.vox_native.json`) are gone. Policy resolves from `mens/config/domain-profiles.yaml` plus the base pin only. A deliberate break of the resolver makes its test fail.
  2. A gate receipt shows each suite's role (primary: paired exact McNemar; guard: `paired_ni` with its margin; small suite: Holm-screened diagnostic), the tri-state verdict, and the exact power to detect the pre-registered effect. An under-powered primary suite yields INCONCLUSIVE, never PASS. A base-vs-base null control run returns no difference.
  3. The policy linter rejects fixtures with a 0.0 floor, a floor below base, `max_mcnemar_p >= 1`, and a policy committed after a receipt it judges. It passes on the committed v2 policy.
  4. Frozen base baselines live in `contracts/mens/frozen-baselines/` (D-2). Changing any one hash-bound input (policy, suites, adapter, base, decode settings, scorer commit) turns the receipt into `needs_re_gate`. `vox mens gate-status` lists every spoke cell's verdict and staleness on a machine with no GPU. `vox mens serve`, the plugin catalog and Axis each flag an adapter whose receipt is stale or failing.
  5. The five v99 harness adapters (0.8B, 2B, 4B, 9B, 27B) have receipts from one recorded batch run with HF sync off. A postmortem generated from those receipts gives each size's verdict with gains/losses and exact p-values recomputed from the item files (cross-check: 4B 31/13 gives p = 0.0096; 27B `harness_combined` 20/30 is not significant; the 27B `agent_episodes` drop is reported separately).

**Plans:** 8/8 plans executed

Plans:
- [x] 662-01-PLAN.md — Tracer: pre-register the v2 harness and rust policies, freeze the 4B base, re-gate 4B via `eval-gate --spoke harness`, tri-state receipt, minimal `gate-status` (wave 1)
- [x] 662-02-PLAN.md — Tri-state `GateState::Inconclusive` and bound-input staleness (`gate_state_bound`), hub-card state (wave 1)
- [x] 662-03-PLAN.md — Full verdict precedence (McNemar + power, guard NI, Holm), oracle and null-control tests, policy linter (wave 2)
- [x] 662-04-PLAN.md — Freeze remaining four sizes and the rust base for all five, fail-closed resolver (no heuristics), shared gate flag reader under `mens` (wave 2)
- [x] 662-05-PLAN.md — One resolver in eval-gate, delete per-size YAMLs/table/probe, hash-bound honest receipts, schemas, 27B FAIL (wave 3)
- [x] 662-06-PLAN.md — Full `gate-status`, serve warning, MensCatalog `gate_warning`, gated condense registration (wave 3)
- [x] 662-07-PLAN.md — Axis `GateBadge` with Playwright stepper over four states (wave 4)
- [x] 662-08-PLAN.md — Recorded five-size re-gate batch, reproduction tests, receipt-generated postmortem (wave 4)

**Research**:
- Run Spike S3 first: put the v99 item files through the new gate, no retraining, `--no-hf-sync`. It is the milestone's headline answer and becomes the GATE-08 evidence.
- Cross-check exact power and NI results against an independent oracle.
- Plan-time questions: can serve/`vox-orchestrator` read `vox-populi::spoke_gate_rows` without a new crate edge (otherwise use hash/mtime staleness)? Which spoke-gate schema does the HF publisher stage?
- Is the `INITIAL_LADDER` fake-green reachable? The full fix is in Phase 663.

**User-only**: None. D-2 is decided.
**UI hint**: yes

### Phase 663: Attempt Ledger, Training Preflight & Spoke Scorecard

**Goal**: Every training attempt on a spoke cell (spoke × size) is recorded with its receipt and a diagnosis, capped at three, and blocked unless it changes the diagnosed cause. The Axis `mens` view shows the true state of every cell instead of a hard-coded green ladder.
**Depends on**: Phase 662 (receipts, tri-state verdicts and the GATE-08 re-gate seed the ledger)
**Requirements**: LEDG-01, LEDG-02, LEDG-03, LEDG-04, LEDG-05, LEDG-06
**Success Criteria** (what must be TRUE):
  1. `vox mens attempt record` stores an attempt for a spoke × size cell with its receipt and one diagnosis class (gate/bookkeeping, data, hyperparameters, capacity limit). `vox mens attempt status` prints each cell's attempts as n/3 with the diagnoses.
  2. The ledger refuses a fourth completed attempt on a cell, any attempt after a capacity-limit diagnosis, and any attempt whose manifest leaves the diagnosed cause unchanged. A re-gate of an existing adapter and a capped or incomplete run are logged but leave the count unchanged (D-1).
  3. Training preflight on a capped run marks it `incomplete` before it can count. It reports over-length and truncation counts and LoRA scale against sibling sizes (for example, it flags the 27B run's alpha 8 against 16 at the other sizes).
  4. The harness cells are seeded from the Phase 662 re-gate receipts. The 27B cell carries a diagnosis covering steps, alpha and seq_len; the 4B cell records the seq 1536 vs 1024 comparison. Any retrain this prompts is a ledger attempt that changes only the diagnosed cause, and the cell is abandoned after 3 diagnosed attempts or a capacity-limit diagnosis.
  5. The Axis `mens` view shows a spoke × size scorecard derived from the ledger and receipts (verdict, attempts n/3, diagnosis), with no "TRAINED + GATED" cells left from the hard-coded ladder. A Playwright stepper spec with screenshots covers it.

**Plans**: 7 plans
- [x] 663-01-PLAN.md — Tracer: pure attempt ledger in `vox_populi::mens` (types, schema, path allow-list, hash chain) plus the cap, capacity-limit and cause-change refusals, each mutation-proven (wave 1)
- [x] 663-02-PLAN.md — Truncated and prompt-trimmed row counters in both Candle plugins; skip-stats schema bump; `run_summary.json` carries the counts (wave 2)
- [x] 663-03-PLAN.md — Run-directory reader with derived entry kind, hash-bound receipt reference, post-run preflight (capped marks incomplete, truncation unknown never 0, effective LoRA scale against siblings), `post_run` in `training-preflight.json` (wave 3)
- [x] 663-04-PLAN.md — `vox mens attempt record|status` CLI (no kind flag, `--amend`, `--dry-run`) and the five registry and doc files (wave 4)
- [x] 663-05-PLAN.md — `.vox` seeding script and the five seeded harness ledgers from the v99 runs (2B counted 1/3; others capped, logged; 27B diagnosed; 4B confound recorded) (wave 5)
- [x] 663-06-PLAN.md — `cell_scorecard` library and Tauri `mens_cell_scorecard` reusing the shared gate reader (wave 6)
- [x] 663-07-PLAN.md — Axis `CellScorecard`, removal of the invented ladder data and fabricated state writes, Playwright stepper with screenshots (wave 7)

**Research**:
- Diagnosis-class rules: what evidence assigns each class.
- Instrumentation for the 27B and 4B diagnoses: the `skip_curriculum` jump from 0 to about 239 at seq 1024 is unexplained, and `training_skip_stats.json` has no truncation counter yet.
- Do not reuse the name `mens-spoke-scorecard.v1.json`; it is the existing synthetic roundtrip scorecard.

**User-only**: None. D-1 is decided.
**UI hint**: yes

### Phase 664: Local-First Prediction Engine

**Goal**: Axis can ask a local model for a next-prompt, live-ghost or reply-chips prediction through the one LLM facade. The latency tier is measured on the user's own machine. No text leaves the machine unless the user turns cloud fallback on. Quality is measured offline before any kind reaches the UI.
**Depends on**: Phase 662 by build order only (no code dependency); runs in parallel with Phase 663. Builds on the shipped `vox mens serve` token streaming (SSE, client-disconnect cancellation) and `/metrics` time to first token (commit 273e15da6), which are not re-planned here.
**Requirements**: PRED-01, PRED-02, PRED-03, PRED-04, PRED-05, PRED-06
**Success Criteria** (what must be TRUE):
  1. Calling MCP `vox_predict_complete`, or the matching Tauri command, with kind `next_prompt`, `live_ghost` or `reply_chips` returns a prediction from a local model. Selection goes through `SelectionIntent::chat_predict()` and the call through `vox_actor_runtime::llm`, with no vendor hostname or SDK at the call site.
  2. The time-to-first-token self-benchmark records the host's measured TTFT and assigns `local-live`, `local-turn-end` or `off`. A host whose measured TTFT exceeds the live budget never gets the `local-live` tier.
  3. With `predict.cloud_fallback` off (the default, separate from chat cloud consent), an egress test sees zero outbound prediction requests. With it on, the request carries only the redacted last turn and never terminal or shell history or credential prompts. The test fails if either leaks.
  4. A newer prediction request cancels the in-flight one on both the client and the backend (serve `/metrics` records the cancelled stop). A repeated request within the same turn is answered from the per-turn memo and prefix cache. Prediction telemetry records only counts and latencies (shown, accepted, dismissed), never text.
  5. An offline run on a frozen prediction set reports per-kind quality for the local base model. A kind with no recorded offline result cannot be enabled in the UI.

**Plans**: 9/9 plans executed
- [x] 664-01-PLAN.md — Spike S1: `vox mens predict-bench`, serve prefix-cache hit-token counter, Metal cache-slot override, real Metal run of the 0.8B base, committed TTFT receipt, tier budgets, recorded sharing verdict and dedicated default endpoint, explicit stop rules (wave 1)
- [x] 664-02-PLAN.md — `SelectionIntent::chat_predict()` with a generic `required_param`, the predict-tagged local candidate, fail-closed selector tests (wave 2)
- [x] 664-03-PLAN.md — Privacy core: egress test first, `VOX_PREDICT_CLOUD_FALLBACK`, typed `CloudGrant`, loopback-only route with a candidate-only local attempt, endpoint resolution from the recorded sharing verdict, last-turn context scrubber, message builder, single dispatch site (wave 3)
- [x] 664-04-PLAN.md — Capture exemption for the prediction tools with a table-sweep canary (before registration), engine and `vox_predict_complete` MCP tool with fail-closed gate and tier hooks, per-turn memo, output filters, served-model identity check (wave 4)
- [x] 664-05-PLAN.md — Cancellation chain: serve prefill-disconnect and queued-skip hardening, backend newest-wins supersede registry with engine `select!` (wave 5)
- [x] 664-06-PLAN.md — Measured latency tier from a per-host self-benchmark, demotion, and counts-only telemetry enforced at persistence (wave 6)
- [x] 664-07-PLAN.md — Shared prompt and filter core with caps digest and logic version, frozen synthetic sets with honest provenance, `vox mens predict-eval`, hash-bound offline result format, closed production gate (wave 7)
- [x] 664-08-PLAN.md — Real Metal run recording per-kind offline results with echo baseline, shared DTOs and end-to-end prediction through MCP with capture sweep, status and feedback MCP tools (wave 8)
- [x] 664-09-PLAN.md — Tauri commands with client newest-wins, manifest rows, IPC wrappers, reference page, live Mac smoke with real-serve supersede step, gate sweep (wave 9)

**Research**:
- **Spike S1 (run first).** Measure TTFT (prefill plus one decode step) and p95 for 0.8B Qwen3.5 on Metal, CUDA and CPU with 200-800 token chat tails. Compare prefix-cache hit vs miss, a shared vs a dedicated engine, and 2 vs more cache slots (the prefix cache has 2 slots, so chat and prediction may thrash it). Commit the receipt under `mens/runs/` with the hardware id. S1 sets the tier thresholds and decides whether oMLX is needed.
- **Spike S2** is resolved by commit 273e15da6 (streaming plus disconnect cancellation exist). The open part is whether chat and prediction share one engine.
- The intent is named `chat_predict()` (not `chat_prediction()`), with registry keys added through a generic `required_param`. `ide_autocomplete()` stays reserved for editor FIM.

**User-only**: Optional. Run S1 on the NVIDIA machine so CUDA gets a measured tier; otherwise CUDA stays unmeasured.

### Phase 665: Prediction in the Chat Composer

**Goal**: After each agent turn and while typing, the Axis chat composer offers greyed suggestions and reply chips. The user accepts them with one key or click, and nothing is ever sent for them. Each suggestion shows whether it came from a local or cloud model, and each kind can be switched off.
**Depends on**: Phase 664 (UI-01's extraction and the rule-derived chips may start earlier, because they need no model)
**Requirements**: UI-01, UI-02, UI-03, UI-04, UI-05, UI-06
**Success Criteria** (what must be TRUE):
  1. After its ghost-text primitives move into shared components, the Scriptorium terminal editor behaves exactly as before: its existing Playwright spec passes without changes to its assertions.
  2. After an agent turn, the composer shows a greyed next-prompt suggestion. Tab or Right-arrow fills it into the composer, Enter sends only what the user typed, and nothing is sent automatically.
  3. When the agent asks a structured question, rule-derived reply chips appear first and model-derived chips after them. Clicking a chip fills the composer without sending.
  4. While the user types, live ghost text appears only on a `local-live` host and never comes from a cloud model. At most one ghost shows (popover over rule ghost over model ghost), none appears during IME composition, and requests are debounced.
  5. Suggestions back off after repeated dismissals, each kind has its own toggle, and a badge shows local or cloud origin. Playwright stepper specs with screenshots cover next-prompt, chips and live ghost.

**Plans**: TBD
**Research**:
- **Spike S4.** Locate the Loquela composer and decide where the ghost overlay mounts, including whether its textarea can host the overlay.
- Build new components (`GhostTextOverlay`, `useGhostRequest`, `isGhostAcceptKey`) rather than growing `Loquela.tsx` (2153 lines). Mount inside the existing chat surface, not a new surface.

**User-only**: None.
**UI hint**: yes

### Phase 666: Predict Spoke

**Goal**: The predict cell ends in one of two recorded states. Either a single 0.8B Predict adapter beats its base on a pre-registered acceptance proxy for all three prediction kinds within the latency budget, or the cell is abandoned with receipts after three diagnosed attempts.
**Depends on**: Phase 662 (relative gate), Phase 663 (ledger), Phase 664 (engine, latency tiers, offline set); after Phase 665 by build order
**Requirements**: PSPK-01, PSPK-02, PSPK-03, ROUTE-01
**Success Criteria** (what must be TRUE):
  1. The `predict` profile, mix and frozen suites are committed before any predict receipt exists. The acceptance proxy is pre-registered in the policy, train/test splits are by session hash, and the semantic leakage check passes on the real data and fails on a planted near-duplicate.
  2. One 0.8B adapter answers `next_prompt`, `live_ghost` and `reply_chips`, and abstains when its confidence is below p = 0.25. Its receipt shows PASS on the relative gate and PASS on a separate latency gate. Only then is it registered as a prediction candidate.
  3. Every predict training run appears in `vox mens attempt status` for the predict × 0.8B cell with its receipt and diagnosis. Capped runs and re-gates do not count, and the cell is closed as abandoned after 3 diagnosed attempts or a capacity-limit diagnosis.
  4. Flag-gated randomized exploration logging of routing decisions is live, recording each decision's propensity, so Phase 669 starts with accumulated data (ROUTE-01, decision D-4).

**Plans**: TBD
**Research**: Training data source, volume and licensing; the chat-turn sink used for shadow collection is unverified; the acceptance-proxy definition. Training runs are serialized on the one GPU.
**User-only**: Approve any third-party transcript or data source whose license is unclear.

### Phase 667: Shell & Environment Spoke

**Goal**: The harness has a shell spoke whose skill is measured by actually running commands across OS × shell in a hermetic sandbox. One parser-based safety classifier guards it, and no OS is claimed as supported without a receipt.
**Depends on**: Phase 662, Phase 663
**Requirements**: SHELL-01, SHELL-02, SHELL-03, SHELL-04
**Success Criteria** (what must be TRUE):
  1. `classify_shell_safety_floor` is gone and one parser-based classifier is the only shell safety check. It blocks the obfuscation fixtures (including Windows forms) and allows the benign ones, and a mutation of its rules makes the test fail.
  2. `shell_env_bench` scores items by execution: OS × shell, two accepted golds, differential execution and refusal items, all in a hermetic scratch directory. A timed-out item has its whole process group killed, and three repeated runs give identical scores.
  3. Linux cells grade on the PR gate and macOS/Windows cells on a nightly. The support table lists an OS as supported only when it has a nightly receipt.
  4. Base baselines for the shell cells are committed before the first training run. Every shell training run is a ledger attempt judged by the relative gate, and a cell is abandoned after 3 diagnosed attempts or a capacity-limit diagnosis. `agent-shell-fluency-eval-design-2026.md` states that shell is now a spoke.

**Plans**: TBD
**Research**:
- Sandbox per OS: Seatbelt on macOS, Job Object tree kill on Windows.
- Dialect parsers for bash, zsh, pwsh and cmd.
- Hosted macOS/Windows runner cost and feasibility under the 30/180-minute caps.
- The shared executor generalized from `rust_bench.rs` is built here and reused by Phase 668.
- The `shell-env` profile maps onto `StructuredShell`.

**User-only**: None.

### Phase 668: Polyglot Code Spoke

**Goal**: The harness has a code spoke for TypeScript, Python and Go, judged language by language against its base on private, execution-scored items, and "polyglot" means one thing across the codebase.
**Depends on**: Phase 662, Phase 663, Phase 667 (shared executor)
**Requirements**: POLY-01, POLY-02, POLY-03, POLY-04
**Success Criteria** (what must be TRUE):
  1. `polyglot_code_bench` holds TypeScript, Python and Go items (pooled n≈200) scored by execution. It has a guard suite per language, a private held-out split, and a perturbation canary that flags memorized items.
  2. The gate receipt reports each language separately, with no blended score. MultiPL-E and Aider polyglot results appear in the report, but changing them cannot change the verdict.
  3. Profiles, mixes, policies and docs use "polyglot" only for the TS/Python/Go code spoke. The orphaned `ui-interop` / UI-migration naming is renamed or removed.
  4. Every polyglot training run is a ledger attempt judged by the relative gate, and a cell is abandoned after 3 diagnosed attempts or a capacity-limit diagnosis.

**Plans**: TBD
**Research**: Standard patterns. Check contamination beyond n-gram overlap. Pin MultiPL-E and Aider versions, report-only.
**User-only**: None.

### Phase 669: Router Spoke

**Goal**: A small learned router fills `SelectionIntent` fields more accurately than today's heuristics on held-out traffic, at equal or lower cost. It is switched on only behind a flag and never decides oversight.
**Depends on**: Phase 662, Phase 663; last by build order (after Phases 666-668, so its labels cover the new spokes)
**Requirements**: ROUTE-02, ROUTE-03, ROUTE-04, ROUTE-05
**Success Criteria** (what must be TRUE):
  1. The router suite is built from adjudicated items plus the exploration logs collected since Phase 666 (ROUTE-01), each with its recorded propensity, and router training runs through the ledger (ROUTE-05).
  2. The router is a label-logit classifier on the 0.8B base. Its output is `SelectionIntent` fields, and no code path lets it return a model id.
  3. On a held-out set split by time and by pool, the router beats `classify_task_category`, `classify_tier`, `score_conversational_turn_across_spokes`, Best-Single and Random on end-to-end quality at equal or lower cost. The report gives regret against Oracle.
  4. With the flag off, routing is unchanged. With it on, oversight decisions still bypass the learned router, and a test proves it. Router training runs are ledger attempts, and the cell is abandoned after 3 diagnosed attempts or a capacity-limit diagnosis.

**Plans**: TBD
**Research**: Off-policy evaluation from logged propensities; exploration-logging design and decay in bandit statistics; a decomposed tool-selection spoke already lost 36 pp in v9.7.
**User-only**: None (exploration logging starts in Phase 666, decision D-4).

## Progress

**Execution Order:**
Phases execute in numeric order: 662 -> 663 -> 664 -> ... -> 669. Permitted overlaps:
- Phase 664 runs in parallel with Phase 663 (user build order).
- Phase 665's UI-01 extraction and rule-derived chips may start before Phase 664 finishes.
- Phases 667 and 668 overlap only after 667's shared executor lands.
- All training (663 retrains if any, 666, 667, 668, 669) is serialized on the single GPU.

| Phase | Plans Complete | Status | Completed |
|-------|----------------|--------|-----------|
| 662. Honest Relative Gate & v99 Harness Re-Gate | 8/8 | Complete | 2026-12-11 |
| 663. Attempt Ledger, Training Preflight & Spoke Scorecard | 7/7 | Complete | 2026-12-11 |
| 664. Local-First Prediction Engine | 9/9 | Complete | 2026-12-16 |
| 665. Prediction in the Chat Composer | Wave 2A | Implemented | 2026-12-16 |
| 666. Predict Spoke | 0/TBD | Not started | - |
| 667. Shell & Environment Spoke | 0/TBD | Not started | - |
| 668. Polyglot Code Spoke | 0/TBD | Not started | - |
| 669. Router Spoke | 0/TBD | Not started | - |

## Requirement Coverage

42/42 v1 requirements mapped to exactly one phase (full table in `REQUIREMENTS.md` Traceability).

| Phase | Requirements | Count |
|-------|--------------|-------|
| 662 | GATE-01, GATE-02, GATE-03, GATE-04, GATE-05, GATE-06, GATE-07, GATE-08 | 8 |
| 663 | LEDG-01, LEDG-02, LEDG-03, LEDG-04, LEDG-05, LEDG-06 | 6 |
| 664 | PRED-01, PRED-02, PRED-03, PRED-04, PRED-05, PRED-06 | 6 |
| 665 | UI-01, UI-02, UI-03, UI-04, UI-05, UI-06 | 6 |
| 666 | PSPK-01, PSPK-02, PSPK-03, ROUTE-01 | 4 |
| 667 | SHELL-01, SHELL-02, SHELL-03, SHELL-04 | 4 |
| 668 | POLY-01, POLY-02, POLY-03, POLY-04 | 4 |
| 669 | ROUTE-02, ROUTE-03, ROUTE-04, ROUTE-05 | 4 |

## Roadmap Decisions (flagged for the user)

- **Eight phases with no granularity setting.** Without a setting, the default target is 4-6 phases. The roadmap keeps the eight phases of the user-fixed build order because each one is a separate delivery boundary with its own gate or training cell. Merging any two would mix a no-training phase with a training phase, or put two spokes' give-up cells in one phase.
- **An abandoned cell is an honest outcome, not a missing one.** PSPK-02, SHELL-04, POLY-04 and the ROUTE requirements need a gate PASS. If a cell is abandoned under the give-up rule (3 diagnosed attempts or a capacity-limit diagnosis), its requirement closes as "Abandoned (receipts attached)", and the milestone audit must report it that way, never as complete.
- **Router training is ledger-governed** (ROUTE-05, added at user approval).
- **Harness retraining is diagnose-only** (decision D-3): Phase 663 settles the 27B and 4B diagnoses; retraining harness cells to PASS is not a v1 requirement.
- **One frozen prediction set family.** PRED-06 (offline quality before the UI, Phase 664) and PSPK-01 (Predict spoke suites, Phase 666) should use one sealed set family, so the base-model numbers and the spoke gate share items. PSPK-01 then adds the pre-registered proxy, session-hash splits and the leakage check.
- **Router exploration logging starts in Phase 666** (decision D-4, ROUTE-01), so Phase 669 has data when it trains.
- **Streaming is not planned work.** `vox mens serve` SSE streaming with disconnect cancellation and `/metrics` TTFT shipped in commit 273e15da6. Spike S2 is therefore resolved, and Phase 664 only consumes it.

---
*Roadmap created: 2026-12-11*
