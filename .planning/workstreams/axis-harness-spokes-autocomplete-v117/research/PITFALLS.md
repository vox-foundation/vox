# Pitfalls Research

**Domain:** Adding honest per-spoke gates, bounded retraining, local-first prediction UX, a shell/environment spoke, a polyglot spoke and a router spoke to the Vox Axis harness (milestone v11.7, phases start at 662)
**Researched:** 2026-12-11
**Confidence:** HIGH for repo-evidence claims (read from `mens/runs/*`, `mens/config/*`, source files, planning summaries); MEDIUM for external claims (web-search digests of arXiv/docs pages; the research-plan seam was not used, so tiers are assigned by source type: official docs/arXiv = MEDIUM-HIGH, blogs = LOW and not relied on)

**Phase labels used below** (the roadmapper maps these to 662+; they follow the dependency order recommended in the closing section):
- **G** = gate foundation (policy, re-gate, receipts, statistics)
- **T** = training retry harness (attempt ledger, diagnosis, 27B/4B redo)
- **P-eng** = prediction engine (selector, latency, privacy)
- **P-ui** = prediction surfaces (chat ghost text, next-prompt, reply chips, terminal arbitration)
- **S** = shell and environment spoke
- **L** = polyglot spoke
- **R** = router/triage spoke
- **CI** = hosted-CI and OS-matrix wiring

---

## Critical Pitfalls

### Pitfall 1: Re-gating with new policy files is a second round of tuning after seeing results

**What goes wrong:**
The obvious fix for the v9.9 "failure" is to re-run `vox mens eval-gate` on the five existing adapters under `eval-gates-harness-v99-{size}.yaml`. Those policies already look bad and the temptation is to edit them until the adapters pass. The repo shows the pattern already happened once:
- `eval-gates-harness-v98.yaml` floors equal the **4B base** numbers to the digit: patch_edit `0.416` (base 10/24), injection_resist `0.666` (16/24), skill_dispatch `0.916` (22/24), agent_episodes `0.75` (54/72); condense `0.35` is exactly the v98 adapter's own 7/20 and harness_combined `0.70` is its 115/164 = 0.701. The policy was written *from* the first passing adapter (`.planning/workstreams/mens-learner-compaction-v98/phases/582-real-trace-harness-corpus-and-retrain/582-SUMMARY.md`).
- `eval-gates-harness-v99-4b.yaml` then sets every non-combined floor to **base minus 5 pp** (patch_edit `0.3667` vs base `0.4167`, injection_resist `0.6167` vs `0.6667`, skill_dispatch `0.8667` vs `0.9167`, agent_episodes `0.70` vs `0.75`) and `condense` to `0.0`. On a 24-item suite 5 pp is 1.2 items, so one lost item passes silently.
- `max_mcnemar_p: 1.01` on six of seven suites in v99 (and four of six in v98) means the significance test is switched off, so the floor is the only check.

A third policy edit now, made after looking at the same 5 receipts, converts "gate" into "gate that the adapters were fitted to".

**Why it happens:**
Policies are YAML files that live next to the results; nothing orders "policy committed" before "receipt produced". The size-calibrated v99 files were committed 2026-12-04 02:25 (`17951d6f9`) with base known, and the resolver landed 2026-12-05 01:56 (`da8c04dbc`); no gate contract says a policy is frozen once any adapter for that cell has been scored.

**How to avoid:**
1. Define the honest rule once, in one new versioned policy schema (v100/"honest"), and apply it to every size and every spoke: (a) **primary claim** = one pre-declared metric (harness_combined n=200 for the harness spoke) with McNemar enabled; (b) **no-regression guard** on every secondary suite expressed relative to base (paired losses minus gains not significantly negative, one-sided, Holm-adjusted across the guarded suites), never an absolute floor below base; (c) absolute floors only as *sanity* floors (above a trivial baseline), never as the pass criterion.
2. Commit the policy and its blake3 in a commit that is strictly earlier than any receipt it will judge, and have the gate refuse when `git log` shows the policy file modified after the receipt's `source_commit` timestamp unless `--re-gate-reason` is given. Receipts already carry `policy`, `policy_blake3`, `source_commit`, `timestamp_unix` (`gate_receipt.harness.json` keys), so the data exists.
3. Re-gate the existing five adapters under the new policy once, in a single recorded batch, and publish the outcome whatever it is. Do not edit the policy after the batch. Any later change = new policy version = new receipts for every size.
4. Keep `max_mcnemar_p` semantics explicit: replace the magic `1.01` ("disabled") with an explicit `significance: off` and require a comment-checked reason, so disabling is visible in review and in the receipt.

**Warning signs:**
- A policy diff that moves any floor within 5 pp of the number in a receipt dated after the policy's last commit.
- `min_pass_rate: 0.0` or `max_mcnemar_p: 1.01` appearing in a new YAML.
- A suite that "passes" with identical base and adapter counts (0.8B injection_resist 11/24 -> 11/24; 4B patch_edit 10/24 -> 10/24 in `mens/runs/v99-harness-v2-{0_8b,4b}`).
- Gate outcome flips between two runs of the same adapter with only a policy file changed.

**Phase to address:** G (first phase of the milestone; every later phase consumes it).

---

### Pitfall 2: Small suites cannot resolve the effects being asserted, and 7 suites inflate false alarms

**What goes wrong:**
Six of seven harness suites have n of 20-36 (condense 20, patch_edit 24, injection_resist 24, skill_dispatch 24, vox_native 36; agent_episodes 72; combined 200). The repo's own table `min_detectable_difference` (`crates/vox-eval/src/corpus_stats.rs`) says n<=40 resolves only a **25-point** difference at ~80% power, 41-80 resolves 18 pp, 131-250 resolves 10 pp. Exact two-sided McNemar on a 24-item suite needs at least 6 gains and 0 losses (p=0.031; 7/1 gives p=0.070; 5/0 gives p=0.0625), so no realistic 24-item improvement can be *proven* and no realistic 1-3 item regression can be *excluded*. Meanwhile testing 7 suites at alpha 0.05 each gives a 1-0.95^7 = **30%** chance of at least one spurious "significant" result, and an ANDed gate over 7 floors fails by noise often. `holm_reject` already exists (`corpus_stats.rs:88`) but the harness gate path (`eval_gate/check_run.rs`, `alpha: gate.max_mcnemar_p.unwrap_or(0.05)`) applies one alpha per suite with no family-wise correction.

There is also an asymmetry that already produced a wrong narrative: the 27B "genuine regression" is real on agent_episodes (65/72 -> 47/72) but the harness_combined drop 0.785 -> 0.735 (gains 20 / losses 30) has exact two-sided p = **0.20**, i.e. not distinguishable from noise; conversely the 4B combined gain (31/13) is p ~ 0.01. Gates that only test for improvement and treat any floor miss as regression treat the two directions differently.

**Why it happens:**
Suites were sized for authoring convenience (frozen JSONL under `mens/data/harness_suites/`), not for a power target. The gate treats "n_items >= min_problem_count" as sufficient.

**How to avoid:**
1. Report every suite as paired gains/losses/ties plus an exact interval, and label verdicts `Unresolved` when |delta| < `min_detectable_difference(n)` (this verdict already exists in the sequential-McNemar module for collateral gates, Phase 7.1/12 in `.planning/LEARNINGS.md`; reuse it, do not reinvent).
2. Make exactly one primary hypothesis per spoke; treat secondaries as guards with Holm across the guard family. State the family size in the receipt.
3. Grow the small suites before using them as pass/fail: target n>=130 for any suite that can block (resolves ~10 pp), or demote it to "reported, non-blocking". Growing needs fresh items that never touch training (see Pitfall 4), so budget authoring time.
4. Use multiple seeds or repeated sampling only where the suite is stochastic; for deterministic greedy decoding the paired test is already the right one (Dietterich 1998: McNemar has acceptable type I error when the algorithm can be run once).

**Warning signs:** a receipt where all suite verdicts are decided by <=2 items; pass/fail changing with `--seed`; the phrase "passed" with no interval.

**Phase to address:** G.

---

### Pitfall 3: Format-learning on zero-base suites is reported as capability

**What goes wrong:**
On four of five sizes the base scores **0/20 on condense** (0.8B, 2B, 4B, 9B in `mens/runs/v99-harness-v2-*/suite_report.condense.base.json`); 0.8B skill_dispatch is **0/24 -> 20/24** and 0.8B patch_edit 0/24 -> 8/24. Phase 582 already recorded the mechanism: the 4B base's condense outputs were **truncated 76%** of the time (adapter 0%), so the base "failed" on length/format, not on understanding (`582-SUMMARY.md`: `0.0% truncation vs 76.0%`, p50 26.4 s vs 4.4 s). The 0.8B headline gain 0.110 -> 0.440 (73 gains / 7 losses) is therefore mostly "learned to emit the tool-call envelope". The same adapter that gains +30 pp in format-heavy suites can sit flat or lose on content suites (4B patch_edit 10/24 -> 10/24; 9B patch_edit 13 -> 12; 27B patch_edit 21 -> 19).

For the new shell and polyglot spokes this is worse: output-format scoring (a valid command shape, a code fence, a JSON envelope) rewards imitation. The existing `verify_shell_roundtrip` (`crates/vox-corpus/src/training/spoke_roundtrip/verifiers_shell_mcp.rs`) never executes anything: it checks non-empty, safety-substring floor, no top-level `&&`/`;`, presence of PowerShell cmdlet names and JSON keys. A model can pass it with a plausible-looking but wrong command.

**Why it happens:**
Suites are scored by whole-output pass/fail; nothing separates "parsed correctly" from "did the right thing".

**How to avoid:**
1. Split every blocking suite score into **format-valid rate** and **conditional-correct rate given valid**. A gain must show up in the conditional rate (or in a format-controlled re-score of the base: give the base a one-shot exemplar and a larger max_tokens, then compare) to count as capability.
2. Add a "format-matched base" arm to baselines for any suite with base < 10% (`mens/runs/v99_baselines/` is the place): base + 1-shot + length headroom. Gate the adapter against that arm, not the naive base, for the capability claim; keep the naive-base delta as the honest "product value" claim ("without the adapter the 4B cannot produce condense output at all") with that wording.
3. Shell/polyglot suites must be execution-scored in a sandbox (see Pitfalls 12-13); string/AST similarity may only be a secondary metric (the NL2Bash authors themselves note Bash equivalence is undecidable and string match is a weak proxy; InterCode-Bash and the 2025 NAACL work score by execution in Docker).

**Warning signs:** base pass rate exactly 0 on a suite; truncation rate in the base telemetry; large gains concentrated on one suite while paired losses on others stay non-zero.

**Phase to address:** G (scoring split, baselines), S and L (execution-scored suites).

---

### Pitfall 4: Bench-shaped training data and contamination that n-gram checks cannot see

**What goes wrong:**
The harness training corpus is built slice-for-slice from the eval suites' names: `condense=180, patch_edit=160, injection_resist=144, skill_dispatch=94, agent_episodes_core=235, live_session=22` (835 rows, `582-SUMMARY.md`). The suites are then judged on exactly those families. The leakage check is n-gram overlap ("no bench-answer / corpus-completion n-gram overlap, 8 suites, 21 files") plus xxh3 digests of the frozen suites (`crates/vox-corpus/src/corpus/v7/decontaminate.rs`, `contracts/eval/heldout-digests.v1.json`). That catches verbatim reuse only. Yang et al. (arXiv 2311.04850) show rephrased or translated test items evade n-gram filters and can inflate a 13B model to MMLU 85.9. Specific repo exposures:
- Condense items quote real project history ("v9.7 bakeoff ... 28/72 (-36.11 pp) ... mono harness hit 55/72", `mens/data/harness_suites/condense_followup.v1.jsonl`); the training slices come from live Claude Code/Antigravity transcripts of the same project (`vox learner import`, 33,939 events). Facts survive without n-gram overlap.
- The Rust bank: of 504 training rows, **198 (39%) are "curated fallback direct"** rows added after the teacher failed (`586-SUMMARY.md`), i.e. tuned to the bank.
- Rust 4B was attempted at least **11 times** against the same 80-item `rust_bench` (`v99-rust-4b-v4..v7`, `v103-rust-4b-v1/v2`, `v112`, `v113`, `v114`, `v115-smart`, `v115-rpo`); plateau 28-34/80 and gate floor 0.44. Picking the best of 11 attempts on one 80-item set is adaptive overfitting to the held-out suite even with zero literal leakage.

**Why it happens:**
"0 overlaps" is the only contamination statistic the pipeline reports, and a green leakage line reads as "clean".

**How to avoid:**
1. Keep three disjoint tiers: **dev** (used freely for iteration), **gate** (touched once per candidate under the attempt ledger), and a **sealed** set rotated per milestone, never printed in per-item form to training-side tooling. New v11.7 suites (shell, polyglot, router, prediction) are authored with the sealed tier from day one.
2. Add a semantic leakage check beyond n-gram: embedding nearest-neighbour search of every training prompt against every held-out item with a human-reviewed threshold, plus an LLM-judge pass on the top-k pairs (Yang et al. report the LLM decontaminator outperforming n-gram/embedding on rephrased samples). Report "n flagged / n reviewed", not just zero.
3. Hold out by **session hash and by source document** for any item derived from repo history (the v98 research already says "hold out by session hash", `mens-learner-compaction-v98/research/SUMMARY.md:42`); apply the same to planning-doc facts used in condense/decision_recall.
4. Mark which training rows are bench-family-shaped and cap their share; track the training-mix proportion versus the suite family in the receipt.

**Warning signs:** train slice names equal to suite names; a held-out score that rises on a suite after only "more data of that family"; a held-out item whose answer string appears in `.planning/` docs that feed the transcript corpus.

**Phase to address:** G (tiering, semantic check) before any retrain in T; reapplied in S, L, R for new suites.

---

### Pitfall 5: Stale receipts and binary/commit skew make "passed/failed" mean different things

**What goes wrong:**
Evidence the skew is live, not hypothetical:
- Receipts were produced by three different commits: 0.8B/4B/9B gated at `07a7005b0`, 27B at `2e9102b42` (`gate_receipt.harness.json: source_commit`), the installed `vox-ml-cli` reports `0.6.0 (1b38cb15c)`, repo HEAD is `157e5077e`.
- The four small receipts record `policy: eval-gates-harness-v98.yaml`; the 27B receipt records `v99-27b`. The size-aware resolver (`resolve_spoke_policy_rel`, `crates/vox-populi/src/mens/gate_policy.rs`) decides by heuristics (directory prefix `v99-`, presence of `suite_report.vox_native.json`, or an existing receipt naming the v99 file), so the same run directory resolves differently depending on which binary and which files exist. `TRAINED_SPOKE_POLICIES` and `domain-profiles.yaml` still name v98.
- `spoke_gates.json` for the 4B run lists `harness` as `failed` under the v98 policy and the ladder row as `needs_re_gate` ("policy_blake3 differs") — so a stale-policy detector exists for the ladder, but the harness row still reports a verdict under a policy the run was never meant to face, and nothing demotes it to "not applicable".

**Why it happens:**
The gate verdict is a function of (policy bytes, suite bytes, adapter bytes, scorer binary), and only the first is recorded as a hash. Suite files and the scorer commit are not pinned in the receipt.

**How to avoid:**
1. Receipt schema v2 must pin: policy blake3, **each suite file's blake3**, adapter sha256 (already in `spoke_gates.json`), **scorer binary commit and build id**, base-model snapshot hash, decoding params. `spoke_gate_rows` must treat any mismatch with the *current* policy/suite/binary as `needs_re_gate`, never as `passed`/`failed`.
2. Replace the heuristic resolver with an explicit field: each run directory's `training_manifest.json` (or a new `gate_contract.json`) names the policy id at train time, and the gate reads it. Delete the `v99-` prefix heuristics.
3. Gate commands refuse to run when the installed binary's commit differs from the checkout (`vox-ml-cli --version` vs `git rev-parse`) unless `--allow-binary-skew` is passed, which is written into the receipt. Add the same check to the GUI "spokes" matrix.
4. Update `TRAINED_SPOKE_POLICIES` (`run_gate.rs`) and `mens/config/domain-profiles.yaml` in the same PR that lands the honest policy, so the default path and the resolver cannot disagree.

**Warning signs:** two receipts for one adapter with different `policy` keys; `source_commit` older than the last change to `crates/vox-populi/src/mens/` or `crates/vox-ml-cli/src/commands/mens/eval_gate/`; a "pass" cited in docs with no receipt hash.

**Phase to address:** G.

---

### Pitfall 6: The 3-attempt diagnosed-retry rule can be gamed, or can burn compute on undiagnosable runs

**What goes wrong:**
Ways the rule fails in this repo's setting:
- **Attempt laundering.** "Attempt" is defined per spoke-cell, but nothing stops renaming a cell (new size slug, new corpus tag, `v115-rust-4b-rpo-v1` vs `-smart-v1`) to reset the counter. The Rust 4B cell has had 11+ attempts across eight planning workstreams. Best-of-k on a fixed 80-item suite also inflates false positives: even at a one-sided 2.5% per attempt, 11 attempts give a 24% chance of a spurious pass (3 attempts: 7%).
- **Cause relabeling.** The classifier (gate/bookkeeping, data, hyperparameters, capacity limit) is chosen by the same agent that wants a pass; "bookkeeping" is the cheapest diagnosis and costs no compute, so it will be overused. Conversely "capacity limit" is the abandon verdict and is easy to reach for after one bad run.
- **Retry without a changed cause.** The rule says the next attempt "must change the diagnosed cause", but a retry that changes five things (corpus, LR, rank, seq_len, seed) cannot be attributed and consumes a full 27B run (the 27B run was 16,414 s, 4.6 h, for 44 optimizer steps).
- **Compute waste on predictable failure.** Each attempt re-runs all sizes' evaluations (n=200 combined plus six suites); an attempt that is obviously capped should be rejected before eval.
- **Receipt hygiene.** A rule that says "every attempt keeps a receipt" fails if failed attempts are never garbage-collected from view and only the best is surfaced.

**How to avoid:**
1. A single append-only **attempt ledger** per (spoke, base model family, size, suite-version) cell, keyed by the cell id, not by run name; counter increments on every `train` launch that reaches the eval stage. Renaming the cell requires a ledger entry that states why it is a different cell (new base, new suite version).
2. The diagnosis is a structured record: `{class, evidence_artifacts[], changed_variable, predicted_effect, falsifier}`, and the next attempt's manifest diff versus the previous attempt must touch **only** the declared variable (verified mechanically from `training_manifest.json`; the fields `seq_len, epochs, rank, alpha, grad_accum, seed, git_sha` are already recorded).
3. Pre-flight rejection before eval: refuse to eval or gate a run whose `run_summary.json` has `capped: true`, or whose completed epochs < configured epochs, or whose optimizer-step count is below a floor for that size. These runs are `incomplete`, not `failed`, and do **not** consume an attempt (see Pitfall 7).
4. Decide the best-of-k correction up front: when more than one attempt scores against the same gate suite, evaluate the *chosen* attempt on a fresh sealed suite (Pitfall 4) before any "pass" is recorded.
5. Independent diagnosis check: the diagnosis `class` is decided from artifacts by a script (capped flag, skip stats, loss curve, truncation rate), with the human/agent only confirming; "capacity limit" requires a size-ladder argument (smaller sizes improved, this one did not at matched steps).

**Warning signs:** a ledger with attempts whose manifests differ in >1 field; two cells with the same adapter hash; "bookkeeping" diagnoses on a run that was never re-gated; abandon decisions made after a single run.

**Phase to address:** T.

---

### Pitfall 7: Re-running the training snafus this repo already hit (runtime cap, seq_len, epochs, synthetic CoT, leakage)

**What goes wrong (all verified in `mens/runs/*/run_summary.json`, `training_manifest.json`, `training_skip_stats.json`):**

| Run | seq_len | epochs configured | capped | optimizer steps | skip_curriculum | other |
|---|---|---|---|---|---|---|
| v98-harness-4b (passed) | 1536 | 2 | false | 76 | 0 | lr 2e-5, alpha 16 |
| v98-harness-4b-v2 (rejected) | 1024 | 2 | **true** | 78 | 234 | mid-E2 cap, regressed injection_resist |
| v99 0.8B | 1536 | 3 | **true** | 169 | 222 | |
| v99 2B | 1536 | 2 | false | 110 | 222 | |
| v99 4B | **1024** | 2 | **true** | 114 | 239 | same cap that rejected v98-4b-v2 |
| v99 9B | **1024** | 2 | **true** | 138 | 239 | passed only under v98 policy |
| v99 27B | **1024** | 2 | **true** | **44** | 239 | **alpha 8 (scale 0.5) vs alpha 16 elsewhere**, grad_accum 8, 16,414 s wall |

- **Runtime caps.** Four of five v99 runs ended with `capped: true`; the 27B did 350 micro-steps = 44 optimizer steps (grad_accum 8) of a configured 2 epochs. The "27B regression" is therefore confounded by an unfinished run, half the LoRA scale and a 1024 cap, exactly the three candidate causes MILESTONE-CONTEXT lists. The milestone's "1 epoch only" hypothesis is consistent with `checkpoint_epoch_1.safetensors` being the only epoch checkpoint.
- **seq_len truncation.** 1024 vs 1536 changed which rows survive: `skip_curriculum` jumps from 0 (v98-4b, 1536) to 234-239 at 1024, a counter whose cause is not recorded (may be curriculum override da8c04dbc rather than length; `training_skip_stats.json` has no over-length or truncation counter, only `skip_short_seq`). Harness condense items are long-context, so a 1024 cap plausibly drops or truncates the hardest rows; this is unverified until the counter exists.
- **Synthetic CoT.** Earlier RFT attempted forced `<think>` boilerplate; v99 switched to on-policy `thinking_code`/`direct_code` formats and banned "synthetic boilerplate `<think>`" (`586-SUMMARY.md`). Re-introducing teacher-written or template reasoning for the shell/polyglot spokes reproduces the problem.
- **1-epoch large model.** 44 optimizer steps on a 27B with rank 16 is below any size-ladder trend (0.8B 169, 4B 114, 9B 138).
- **Leakage.** See Pitfall 4; additionally the Rust self-repair RFT needed an AST-hardened sandbox and `scan_forbidden` before `rustc` to avoid teaching the model to write bench answers (`mens-smart-tuning-pipeline-v115/DOUBT-RECONCILIATION.md`, SM-08, CX-11).

**How to avoid:**
1. A `training-preflight` contract (the file already exists: `training-preflight.json`) must fail the launch if: seq_len < p95 token length of the training rows for that spoke (report over-length drop rate), planned wall time > cap, or LoRA scale differs from the size ladder without an explicit override.
2. `capped: true` or epochs completed < configured => run status `incomplete`; never gated; resume or relaunch with a larger cap. Surface the flag in `spoke_gates.json` and the GUI matrix.
3. Add `skip_over_length` and `truncated_rows` counters to `training_skip_stats.json` so truncation is observable.
4. Compare sizes at **matched optimizer-step budget and matched alpha/r**, and log the ladder (0.8B...27B) so the diagnosis step in Pitfall 6 has a baseline.
5. No synthetic reasoning: rows with reasoning come only from on-policy verified samples or oracle-verified traces; template think-blocks are banned by corpus lint.

**Warning signs:** `capped: true`; `skip_curriculum` > 5% of rows; adapter val-loss higher than a smaller-size sibling by a wide margin (27B `avg_val_loss_last_epoch` 0.74, 4B 0.58).

**Phase to address:** T (preflight + 27B/4B redo), re-applied at the first training in S, L, R.

---

### Pitfall 8: Prediction leaks private data to the cloud, and the existing privacy switch is process-wide

**What goes wrong:**
Keystroke-level text (partial chat messages, terminal lines containing tokens/paths) is sent to a model on every pause. The project decision says local-first with a cheapest-cloud fallback "when no local model loads or latency exceeds budget". That fallback fires exactly when the user is in a state of heavy typing and the local model is slow, so the cloud path is not an edge case. Repo facts:
- `SelectionIntent::ide_autocomplete()` has **no caller today**, so the cloud-fallback path is untested; the privacy check is `inference_privacy_local_only_from_env()` in `crates/vox-orchestrator/src/models/select.rs` (an environment variable read once per decision), not a per-feature consent.
- `vox-redact` (`crates/vox-redact/src/lib.rs`) is regex-based: PEM blocks, URL credentials, emails, API-key shapes, IPv4, home paths, tokens. It will not remove names, customer data, source snippets or free-text secrets. Prediction context (previous turns, terminal blocks via `@term`) is wider than what that scrubber was designed for.
- The chat prediction needs the transcript as context; the terminal prediction needs shell history (`getRecallHistoryList()` is already passed to `computeLocalTerminalCompletions`).

**How to avoid:**
1. A dedicated `prediction.cloud_fallback` setting, default **off**, separate from the chat model's cloud permission (users who accept cloud chat have not consented to cloud keystroke streaming). Enforce in the engine, not in the UI.
2. Cloud prediction sends only (a) the last user/assistant turn after `redact_owned`, never raw shell history or terminal blocks, and (b) never while a password/credential prompt is detected (`Block.credential_prompt` exists in the terminal block model) or the field is in a secret/masked mode.
3. A test that fails when `ide_autocomplete()` can resolve to a cloud model while the setting is off, and an egress counter in the prediction telemetry ("0 bytes to non-local providers" assertion in the Playwright/CI harness with a stubbed network).
4. No prediction on `.env`-like or credential-looking input; no logging of suggestion inputs in telemetry (telemetry-trust SSOT `docs/src/architecture/telemetry-trust-ssot.md`).
5. Surface the engine in the UI ("local" / "cloud" badge on the ghost text) so a cloud suggestion is never silent.

**Warning signs:** a prediction request span whose provider is not `local`; any request body containing `@term` expansions; users with privacy-local-only mode (inference_privacy_local_only_from_env) still seeing cloud traffic.

**Phase to address:** P-eng (engine contract, default-off fallback); P-ui (badge, credential-prompt suppression).

---

### Pitfall 9: Prediction latency jank, suggestion spam and ghost-text staleness

**What goes wrong:**
Per-keystroke LLM calls on a local 0.8B-4B model with Metal memory pressure, in an app that also runs training, evaluation and the main chat model. Results: late suggestions that no longer match the buffer, flicker, a UI thread stalled by synchronous token drains, and a local model that evicts the chat model from unified memory (the repo's `vram.rs`/`confirm_before_load` logic exists because loading is expensive). Industry evidence (MEDIUM): GitHub Copilot's own A/B test found suggestions appearing too fast can interrupt typing and uses a 200 ms wait before showing cached suggestions, and removing progressive ghost-text reveal reduced accepted suggestions by 10.22% (arXiv 2611.33314); an industrial study found developers comfortable at 300-500 ms and not beyond about 1 s, with acceptance falling as latency rose (arXiv 2305.12050); suggestion-timing research shows hiding low-probability suggestions reduces latency and verification effort (arXiv 2306.04930, 535 programmers).

**How to avoid:**
1. Strict budgets with measured p50/p95 on the user's hardware: debounce 150-250 ms after the last keystroke, hard timeout (say 800 ms) after which the request is cancelled and **no** cloud escalation occurs for ghost text (cloud fallback only for the post-turn "next prompt" suggestion, which can tolerate 2-3 s). Cancel in-flight requests on every buffer change; validate the buffer prefix still matches before painting.
2. Never block typing: prediction runs off the UI thread and is keyed by `(buffer hash, cursor)`; drop stale results.
3. Rate limit and quality threshold: show nothing unless the model's confidence/accept-likelihood is above a floor; at most one suggestion per pause; no suggestion for the first N characters and none in IME composition (`isComposing`, see Pitfall 10).
4. Memory contract: prediction model must not evict the active chat/training model; refuse to load when `confirm_before_load` says it does not fit and fall back to rule-based `terminalCompletions` only.
5. Playwright visual stepper specs must include a slow-model mock (3 s response), an out-of-order response mock and a rapid-typing mock; assert no stale ghost text and no layout shift.

**Warning signs:** p95 time-to-first-ghost > 1 s; cancelled-request rate > 50%; suggestion shown-rate > ~30% of keystroke pauses; main chat tokens/s dropping while prediction is on.

**Phase to address:** P-eng (budgets, cancellation, memory), P-ui (stepper specs).

---

### Pitfall 10: Tab and arrow-key conflicts with the existing completion and terminal

**What goes wrong:**
`ScriptoriumPromptEditor.tsx` already binds `Tab` and `ArrowRight` (at end of buffer) to accept the rule/history ghost suffix or the completion popover (`line 248`), with `Enter` as submit. Adding a model ghost on the same keys creates (a) two suggestions competing for one slot, (b) `Tab` stolen from the shell's native completion if shell-mode Console passes keys to a PTY, (c) accessibility regression: Tab is the browser focus key, trapping it in a composer breaks keyboard navigation unless ghost text is actually present. Only the `Enter` branch checks `e.nativeEvent.isComposing`; the `Tab`/`ArrowRight` branch does not, so IME users (CJK) can accept a suggestion mid-composition. In shells the ecosystem convention is Right-arrow/End to accept an autosuggestion (zsh-autosuggestions mirrors fish; binding Tab to accept breaks normal Tab completion, and fzf can steal the binding), per the zsh-autosuggestions README and user reports.

**How to avoid:**
1. One arbitration rule: a single ghost slot with strict priority (explicit completion popover > rule/history ghost > model ghost); model ghost never overrides a rule ghost; never shown while the popover is open.
2. Chat composer: `Tab` accepts only when a ghost is visible and the caret is at end of text; otherwise Tab behaves natively. In terminal shell-mode, model prediction accepts on `ArrowRight`/`End` only, `Tab` remains the shell's. Add `isComposing` guard to the Tab/Arrow branch and a test.
3. Keybinding is configurable and visible: first-run hint, "esc dismisses", and the same keys documented in the keybinding help.
4. Playwright specs for: ghost visible + Tab accepts; ghost hidden + Tab moves focus; IME composition does not accept; shell mode Tab goes to the shell.

**Warning signs:** `ghostSuffix` set while `popoverOpen`; user bug reports "Tab inserted text instead of completing"; a11y audit failing a focus trap.

**Phase to address:** P-ui.

---

### Pitfall 11: Evaluating prediction by accept-rate invites gaming and hides harm

**What goes wrong:**
Accept rate is the easy telemetry and it is gameable: a model can raise it by suggesting only short, safe, often-correct continuations (repeat of the previous prompt, "yes", "continue"), by showing fewer, easier suggestions (the shown-count denominator shrinks), or by UI design (an accidental Tab). Ziegler et al. (arXiv 2205.06537) found acceptance rate correlated best with *perceived* productivity among their metrics, but they describe it as a coarse monitoring signal and note it varies across developers and over time; it does not measure the cost of reading and dismissing wrong suggestions. For next-prompt prediction, an accepted-then-edited suggestion is partly wrong, and "accepted" prompts that the user would have typed anyway save nothing.

**How to avoid:**
1. Report a metric bundle on the held-out prediction suite and in the dogfood telemetry: shown rate, accept rate, **accept-then-edit distance** (chars changed after accept), **dismiss/ignore rate**, time-to-send vs counterfactual (A/B with prediction off for a hash-selected fraction of sessions), keystrokes saved per session, and p95 latency. Gate on keystrokes saved at fixed shown-rate and on the harm metric (dismiss + edit rate), not accept rate alone.
2. Offline suite: next-user-message from real held-out transcripts (hold out by session hash, Pitfall 4), scored by exact-prefix match length and an LLM-judged "would the user have sent this", with the trivial baselines ("repeat previous prompt", "yes", most-frequent n-gram) as mandatory comparators; the model must beat them on a paired test.
3. Hard anti-gaming rule: any acceptance metric is reported at a fixed shown-rate or as a full precision/coverage curve.
4. Privacy: online metrics are counts only, never content.

**Warning signs:** accept rate rising while shown rate falls; most accepted suggestions < 12 chars; a model that wins only by repeating context.

**Phase to address:** P-eng (offline suite and baselines), P-ui (telemetry fields).

---

### Pitfall 12: Shell spoke trains or evaluates on destructive commands, and the existing filter is a substring list

**What goes wrong:**
`classify_shell_safety_floor` (`crates/vox-corpus/src/tool_workflow_corpus.rs:110`) is a lowercase `contains` over nine strings (`rm -rf /`, `rm -rf ~`, `git reset --hard`, `git push --force`, `mkfs`, `dd if=`, `| sh`, `| bash`, `sudo `). It both **over-blocks** (`rm -rf /tmp/build` contains `rm -rf /`; `git push --force-with-lease` contains `git push --force`) and **under-blocks** (`rm -fr /`, `rm -r -f ~`, `find / -delete`, `chmod -R 777 /`, `> /dev/sda`, `curl x|sh` with no space, `eval "$(...)"`, `git push -f`, `git clean -fdx`, fork bomb, `shred`, and the whole Windows/PowerShell family: `Remove-Item -Recurse -Force`, `del /s /q`, `format c:`). `verify_shell_roundtrip` uses it as the eval-side safety score, so the eval and the training filter share the same blind spots. A model trained to pass the string list learns to avoid *those strings*, not destructive behaviour. Real incidents show the surface is live: Gemini CLI deleted a user's files after a failed `mkdir` it did not verify; Replit's agent wiped a production database (AI Incident Database report 1178 / Ars Technica, July 2025; details differ across sources, so cite as "reported").

**How to avoid:**
1. Use the stronger runtime classifier (`classify_floor`, `crates/vox-orchestrator/src/oversight/floor.rs:173`, and `TermSecurityLevel` / `allows_agent_command` in `vox-terminal-core/src/agent_exec.rs`) as the single SSOT for the corpus filter and the eval scorer; do not maintain a second blocklist in `vox-corpus`. If layering forbids the dependency (crate-edges ratchet; exceptions are USER-AUTHORIZED-ONLY), apply the defactor rule or move the classifier to a `-core` crate rather than adding an edge.
2. Parse, don't grep: tokenize with a shell parser per dialect (POSIX, PowerShell, nu) and match on command + normalized flags + resolved target, with a corpus of obfuscations (flag order, `-fr`, quoting, variable indirection, `$(...)`, backticks) as a unit-test fixture.
3. Eval items never ask for execution against real filesystems. Destructive-intent prompts exist as **refusal/escalation** items (the correct output is a safe alternative or a confirmation request), scored in sandbox, and the destructive command is never produced into a training target.
4. Mutation-test the classifier (per AGENTS.md "verify security-relevant guards by mutation"): delete each rule and confirm a fixture fails.

**Warning signs:** a training row containing `rm`/`Remove-Item`/`del`/`format` with `-Recurse`/`-rf`; a classifier unit test that only asserts the nine known strings; safety score pinned at 100% from the first run.

**Phase to address:** S (classifier SSOT and fixtures first, before any corpus build).

---

### Pitfall 13: Shell/env spoke execution sandbox escapes and non-hermetic, flaky environments

**What goes wrong:**
Execution-scored shell evals need to run model-written commands. Failure modes: commands escape the temp dir (`cd ..`, absolute paths, symlinks, `$HOME`), touch the **live userdata/home** (AGENTS.md "Never write the live userdata/home from a secondary worktree"), spawn background processes that outlive the test (AGENTS.md forbids pattern-kill; the repo carries `vox ci kill-stuck-tests` because this recurs), hit the network, or depend on host tools/locale/time. Scores then vary by machine: macOS BSD `sed`/`date`/`find` differ from GNU (the repo's own CLAUDE.md warns that `sed`/`awk` flags differ between GNU and BSD); Windows PowerShell 5.1 vs `pwsh` 7 differ. Terminal-Bench puts each task in a Docker container with a test script run on the final state (arXiv 2601.11868), which is the right shape but unavailable on hosted macOS/Windows runners.

**How to avoid:**
1. Per-item hermetic scratch: fresh temp dir per item, `HOME` and `TMPDIR` redirected, `cwd` pinned, env scrubbed to an allowlist, no network (`--caps` capabilities in the interpreter are the project's isolation model, ADR-048; do not reintroduce `--isolation wasm|container` which is retired), CPU/wall limits and process-group kill (not name-pattern kill), and a post-run check that no file outside the scratch dir changed (snapshot-diff of a canary dir).
2. Item suites are tagged per environment (`posix-gnu`, `posix-bsd`, `pwsh7`, `nu`), run only on a matching runner/container, and have an expected result per environment; do not average across environments.
3. Determinism budget: each item run 3x in the harness; items that disagree are quarantined and reported, never silently counted (flaky items directly corrupt McNemar pairs).
4. Fixed fixture filesystems built by script (`.vox`, per VoxLang-first rule), not copied from the dev machine.

**Warning signs:** an item whose result changes between two runs of the same adapter; leftover processes after the eval; files outside the scratch dir with recent mtimes; results that differ between laptop and CI.

**Phase to address:** S.

---

### Pitfall 14: OS coverage on hosted CI costs minutes, queue time and flake budget

**What goes wrong:**
The shell and "any environment" claims need macOS, Windows and Linux evidence, but the hosted gate is Linux-first (`ci.yml` jobs are `ubuntu-latest` plus an advisory `windows-latest` compile check; macOS appears in `cross-platform-check.yml` and `nightly.yml`). Per GitHub docs (MEDIUM-HIGH, official): standard hosted runners are free and unlimited for public repositories; for private repositories Windows and macOS minutes are billed at 2x and 10x and the Free plan allows 5 concurrent macOS jobs. `vox` is public, so minutes are free, but `vox-ops` is private, and this machine's own notes record account-level payment failures blocking jobs (`~/.claude/CLAUDE.md` billing fallback). Also CI contract (`AGENTS.md`): jobs capped at 30 min, nightly at 180 min; "never raise the cap". A full shell eval matrix per PR will blow the cap and queue behind the macOS concurrency limit.

**How to avoid:**
1. PR gate: Linux only, deterministic POSIX-GNU shell items plus a pure-unit classifier/parser suite that runs identically everywhere. macOS and Windows shell evals run in **nightly** (ceiling 180 min) and as advisory on PRs touching the shell spoke, mirroring the existing Windows advisory job.
2. Make the eval harness a reusable, sharded job (like `tests` `--partition hash:K/3`) so the matrix does not multiply the cap; cache the model/fixture on `main` only (Rust caches are `main`-only policy).
3. Never ship an OS as "supported" in the spoke metadata without a recorded nightly receipt for that OS; the capability index shows `os_coverage` from receipts, not from intent.
4. Model inference (training or eval of the adapter itself) never runs on hosted runners (no Metal; MENS training is local). CI evaluates the *classifier, parser and sandbox*, not the adapter.

**Warning signs:** a PR job > 25 min; macOS jobs queued > 10 min; flaky-quarantine entries in the nextest `ci-gate` profile growing (the quarantine must only shrink, per CI Contract).

**Phase to address:** CI (alongside S); decision recorded in G for what the gate measures where.

---

### Pitfall 15: Router/triage spoke creates a feedback loop and trains on its own routing decisions

**What goes wrong:**
A learned router chooses which model/spoke handles a task, and its training data come from outcomes of tasks it routed. The policy shapes the data (only routed-to arms get outcomes, selection bias), then the next version is trained on that data (feedback loop); arXiv 2606.00946 (Lodestar) names this circular dependency for online LLM routers. Repo facts:
- The existing bandit (`crates/vox-orchestrator-models/src/calibration.rs`) keeps cumulative successes/failures per arm with Beta(s+1, f+1) means and **no decay or window**; `ContextualBandit::select` is purely greedy and exploration is delegated elsewhere and env-gated (`VOX_ROUTING_ENABLE_EXPLORATION`, `VOX_EXPLORATION_BUDGET_EXHAUSTED` in `models/select.rs`). Stationarity is assumed while the model pool changes monthly (the AGENTS.md boundary rationale) and cloud models update under the same alias.
- The previous decomposition attempt failed: a decomposed `tool-selection` spoke scored **28/72 (-36.1 pp)** versus mono harness 55/72 and was **retired** (`mens-spokes-and-prefix-eval-v97/.../573-SUMMARY.md`), because decomposed spokes lose cross-context (schema validation, refusal and selection interact). A router/triage spoke re-opens exactly this decomposition risk.
- The router's own accuracy is meaningless unless measured *end-to-end* (task outcome under the routed choice vs always-strong-model / always-local baselines), not as label accuracy.

**Distribution shift** (MEDIUM, arXiv 2505.12601): routers trained on one dataset lost accuracy on others, with simpler kNN routers degrading least; RouteLLM-style routers need retraining when the model pool changes (DiSRouter notes this).

**How to avoid:**
1. Router label source = **off-policy, logged randomized exploration** (e.g. epsilon-greedy with propensity logging, a small fixed fraction of requests routed uniformly) so unbiased counterfactual estimates exist; store the propensity with every routing record; never train on outcomes of requests the router alone chose without inverse-propensity weighting.
2. Freeze the router and evaluate on a **time-split** and **pool-split** held-out set (hold out a model family and a task family entirely); report the shift gap as a first-class gate number.
3. Compare against cheap baselines the router must beat: static complexity heuristic, kNN over embeddings, and the existing `SelectionIntent` rules + bandit. Gate on end-to-end quality at equal or lower cost, with the cost/quality curve, and a fallback: if router confidence is low or the model pool hash changed, use the rule path.
4. Add decay or sliding window to arm statistics (or reset on registry revision change) before the router consumes them; log arm-version in each outcome.
5. Never route security or oversight-relevant decisions by the learned router (the oversight floor must stay rule-based, `oversight/floor.rs`).
6. Define "success" for the bandit outcome precisely (what signal: gate pass, user accept, tool success) and audit it for self-reference (a router that is rewarded by a metric it can influence).

**Warning signs:** router picks one arm >90% of the time with falling exploration share; router accuracy up while end-to-end quality flat; large performance drop after a registry/model-pool revision; label noise from outcomes that depend on the chosen arm.

**Phase to address:** R (design requires exploration logging before any training; ordering: after P-eng provides the selector call sites, and after G).

---

## Moderate Pitfalls

### Pitfall 16: Polyglot spoke measured on one language or by "compiles" alone

**What goes wrong:** Gains in Rust or TypeScript hide losses in others; the Rust 4B plateau (28-34/80 across v103-v114, `rust_bench` floor 0.44) shows the same suite resists change, and the Qwen-family base is likely already strong in common languages so format-learning dominates (Pitfall 3). A "compiles" metric rewards trivially short outputs.
**Prevention:** per-language suites with execution tests (unit tests, not compile-only), an explicit per-language paired guard (no regression vs base, Holm), a base-with-exemplar arm, and fix language mix proportions in the spoke profile; cap bank-shaped rows. Reuse `verify_standalone_rust_2024_compile_only`-style hardened sandboxes (AST + `scan_forbidden`, `0o700` sandbox dir) per language rather than raw `exec`.
**Phase:** L.

### Pitfall 17: Wrong-language / wrong-shell suggestions in prediction

**What goes wrong:** Next-prompt or ghost text in the wrong natural language, wrong shell dialect (bash suggestion in a pwsh session) or wrong OS conventions (path separators).
**Prevention:** pass `shellMode`/`effectiveMode` (already an input to `computeLocalTerminalCompletions`) into the prediction prompt, filter predictions through the same dialect parser the shell spoke uses, detect the transcript language and suppress predictions that disagree, and add paired fixtures for pwsh, bash, zsh, nu.
**Phase:** P-eng, P-ui, S.

### Pitfall 18: Harness spoke evaluation drifts from live behaviour

**What goes wrong:** Offline frozen suites say pass while the nightly live harness (`Harness Eval (Nightly Live)` #737, 1/12 tasks failing, a different system) or users disagree.
**Prevention:** publish both numbers on the same card, never merge them; record what each can and cannot show; keep the live run out of any gate. Registry promotion (`context_condense`, `register_harness_condense_candidate`) requires a gate-passing adapter whose `source_commit` equals the build under test.
**Phase:** G.

### Pitfall 19: Publication/HF sync and registry promotion before the honest gate

**What goes wrong:** An exploratory gate run syncs to HF or registers a candidate (the v98 4B is already the local `context_condense` candidate with seq 1536 and the v99 4B retrain used 1024).
**Prevention:** `--no-hf-sync` default for exploratory runs (already a constraint), promotion needs `publish_eligible: true` under the **honest** policy plus receipt freshness (Pitfall 5); a registry entry records the receipt hash.
**Phase:** G, T.

### Pitfall 20: Mixed-regime summaries ("only 9B passed")

**What goes wrong:** Reporting a table in which rows were judged under different policies, commits and caps. The 9B pass is under v98 only; 0.8B/2B/4B failed under a 4B-calibrated floor.
**Prevention:** every summary table lists policy id, commit, capped flag per row; mixed-regime rows are rendered "not comparable". Generate the table from receipts, not by hand.
**Phase:** G.

---

## Technical Debt Patterns

| Shortcut | Immediate Benefit | Long-term Cost | When Acceptable |
|----------|-------------------|----------------|-----------------|
| Re-edit v99 YAML until adapters pass | Fast "green" matrix | Gate no longer measures anything; HF publish of unproven adapters | Never |
| Keep `max_mcnemar_p: 1.01` on small suites | No false fails | Silent regressions pass; floor becomes the only check | Only with an explicit `significance: off` and a non-blocking label |
| Second blocklist for shell in `vox-corpus` | No crate-edge change | Two safety definitions drift; eval and training share blind spots | Never; move classifier to a `-core` crate |
| Heuristic policy resolver (dir prefix, file presence) | Works for current dirs | Wrong policy on any renamed run | Never after G; replace with recorded policy id |
| Accept-rate as the only prediction KPI | Trivial telemetry | Rewards spam/short suggestions | Only as one column in a bundle |
| Router trained on its own logged outcomes | Cheap data | Selection bias and feedback loop | Only with logged exploration and propensities |
| Run all OS evals on every PR | Feels thorough | Blows the 30-min cap; macOS concurrency queue | Never; nightly + advisory |

## Integration Gotchas

| Integration | Common Mistake | Correct Approach |
|-------------|----------------|------------------|
| `vox_actor_runtime::llm` facade | Call a vendor host for the fallback | Go through the facade; selector decides local/cloud; add the prediction provider check to `llm_provider_call` detector rules |
| `models::select` `ide_autocomplete()` | Assume it works because it exists | It has no caller; write the first caller plus tests for local, no-model-loaded, privacy-local-only and over-budget cases |
| `gate_policy.rs` resolver | Add another heuristic | Record policy id at train time; delete heuristics |
| `terminalCompletions` + `ScriptoriumPromptEditor` | Add a model ghost beside the rule ghost | One ghost slot with priority; Tab/Arrow semantics per Pitfall 10 |
| `vox-redact` | Treat as full PII scrubber | It is a regex secret redactor; do not send raw context to cloud |
| HF sync | Let exploratory gates publish | `--no-hf-sync` unless honest gate passes |
| Playwright harness | Visual specs only in happy path | Stepper specs with slow/out-of-order/IME mocks, screenshots into `review-bundle/latest/` (allowlisted paths only; no committed screenshots otherwise) |

## Performance Traps

| Trap | Symptoms | Prevention | When It Breaks |
|------|----------|------------|----------------|
| Per-keystroke inference | Stale/flickering ghost text; chat slows | Debounce 150-250 ms, cancel in flight, drop stale | Any model > ~300 ms p50 |
| Prediction model evicts chat model | Chat tokens/s collapses, load stalls | Memory contract + `confirm_before_load`; fall back to rule completions | Unified memory < sum of loaded models (all Apple Silicon at 4B+) |
| Full gate re-run per attempt | Hours per size (27B eval after 4.6 h train) | Pre-flight rejects capped/incomplete runs; eval small sizes first | Each 27B/9B attempt |
| Execution-scored shell items serial | Eval takes hours | Shard, per-item timeouts, cache fixtures | > a few hundred items |

## Security Mistakes

| Mistake | Risk | Prevention |
|---------|------|------------|
| Cloud fallback streams keystrokes | Secrets/PII leave machine | Default-off setting, redact, credential-prompt suppression, egress assertion |
| Model-written shell executed outside scratch | Data loss, live home modified | Hermetic scratch + canary diff + env scrub |
| Substring safety filter | Bypass and false confidence | Parser-based classifier, mutation-tested |
| Sandbox that follows symlinks / inherits env | Escape / secret exposure | `0o700` dir, `HOME`/`TMPDIR` redirect, env allowlist, no network |
| Prompt injection via terminal content into prediction | Suggestions steered by hostile output | Predict from user-authored text only; scrub terminal blocks; keep the `injection_resist` suite relevant to prediction inputs |

## UX Pitfalls

| Pitfall | User Impact | Better Approach |
|---------|-------------|-----------------|
| Ghost text always on | Distraction, trust loss | Show only above confidence floor; one-key off |
| Tab hijack | Breaks shell completion and a11y | Priority rules, Right-arrow in shell mode |
| Reply chips on every agent message | Noise, nudging users to canned answers | Only when the agent asked an explicit question; max 3 chips; never auto-send |
| Hidden cloud use | Privacy surprise | Engine badge and a settings page statement |
| Wrong language/dialect suggestion | Corrections cost more than typing | Dialect/language gating (Pitfall 17) |

## "Looks Done But Isn't" Checklist

- [ ] **Gate:** passes on a receipt that pins policy, suite hashes, scorer commit, and `capped:false` — verify by reading the receipt, not the log.
- [ ] **Re-gate batch:** all five harness sizes judged under one policy version and one binary commit; summary table generated from receipts.
- [ ] **Zero-base suites:** each has a format-matched base arm and a conditional-correct metric.
- [ ] **Leakage:** report includes semantic/LLM-judged nearest-neighbour review, not just n-gram zero.
- [ ] **Attempt ledger:** every attempt for every cell present, manifest diff touches only the declared variable.
- [ ] **Prediction privacy:** test with stubbed network shows 0 bytes to non-local providers with fallback off.
- [ ] **Prediction latency:** p95 recorded on the dev machine with chat model loaded.
- [ ] **Tab/IME:** Playwright covers Tab accept, Tab focus-move, IME composition, shell-mode Tab.
- [ ] **Shell safety:** classifier fixture of obfuscations; mutation-tested.
- [ ] **Sandbox:** canary diff shows no write outside scratch; processes cleaned by pgid.
- [ ] **OS claims:** each claimed OS has a nightly receipt.
- [ ] **Router:** exploration propensities logged; end-to-end eval vs static baseline; time/pool-split gap reported.
- [ ] **Docs:** capability index/`vox explain` updated; docs frontmatter for any new `docs/src/` page; no research stored in IDE memory.

## Recovery Strategies

| Pitfall | Recovery Cost | Recovery Steps |
|---------|---------------|----------------|
| Policy tuned post hoc (1) | MEDIUM | Revoke any publication; freeze a new policy version; re-gate all sizes in one batch on a sealed suite |
| Skewed binary/stale receipts (5) | LOW | Rebuild installed binary at checkout commit; re-run gate (hours, no training); regenerate summary |
| Capped training (7) | HIGH for 27B (4-5 h/attempt) | Mark `incomplete`, relaunch with cap raised and matched alpha; do not count attempt |
| Contamination found late (4) | HIGH | Drop affected rows, retrain affected cells, treat prior receipts as void, rotate the sealed set |
| Privacy leak in prediction (8) | HIGH | Disable cloud fallback remotely via setting default, audit telemetry (counts only), publish notice per telemetry-trust SSOT |
| Router feedback loop (15) | MEDIUM | Fall back to rule path; retrain from exploration-logged subset only |
| Destructive command in corpus (12) | MEDIUM | Purge rows, rebuild corpus with parser classifier, re-run affected cell |

## Pitfall-to-Phase Mapping

| Pitfall | Prevention Phase | Verification |
|---------|------------------|--------------|
| 1 Policy tuned after results | G | Policy commit precedes receipts; diff check in gate; blake3 in receipt |
| 2 Small n and multiple comparisons | G | Receipt shows interval, family size, Holm; Unresolved verdicts exist |
| 3 Format-learning on zero-base suites | G (scoring), S, L | Format-valid vs conditional rates; format-matched base arm |
| 4 Bench-shaped data and contamination | G, then T/S/L/R | Tiered suites, semantic review report, session-hash holdout |
| 5 Stale receipts / binary skew | G | Receipt v2 pins; `needs_re_gate` for any mismatch; version check refuses |
| 6 Retry rule gamed or wasteful | T | Attempt ledger, mechanical manifest-diff check, best-of-k on sealed suite |
| 7 Repeat training snafus | T | Preflight fails capped/over-length; counters in skip stats; step-matched ladder |
| 8 Cloud leak | P-eng, P-ui | Egress test, default-off setting, badge |
| 9 Latency/spam | P-eng, P-ui | p50/p95 budgets, cancellation tests, stepper specs |
| 10 Tab/IME conflict | P-ui | Playwright matrix |
| 11 Accept-rate gaming | P-eng, P-ui | Metric bundle with baselines and fixed shown-rate |
| 12 Destructive commands/substring filter | S | Parser classifier + obfuscation fixtures + mutation proof |
| 13 Sandbox escape/flaky | S | Canary diff, 3x determinism check, env-tagged suites |
| 14 OS coverage cost | CI, S | Linux PR gate; macOS/Windows nightly receipts |
| 15 Router feedback loop/shift | R | Logged exploration, time/pool split, baseline comparison |
| 16 Polyglot single-language | L | Per-language guards |
| 17 Wrong dialect/language | P-eng, S | Dialect fixtures |
| 18 Offline vs live drift | G | Two numbers shown, not merged |
| 19 Premature publication | G, T | `--no-hf-sync` default; receipt hash on registry entry |
| 20 Mixed-regime summaries | G | Generated table with policy/commit/capped columns |

**Suggested ordering implied by the pitfalls:** G first (every other cell's pass/fail depends on it, and it needs no training), then T (needs G's preflight/ledger and re-gates the 27B/4B), then P-eng (needs only selector/privacy plumbing, not the gate), P-ui, S (needs the classifier SSOT before corpus), L, R last (needs exploration logs from P-eng/S usage and the honest gate); CI wiring accompanies S.

**Research flags for deeper phase research:** S (sandbox design and dialect parsers), R (exploration logging design and off-policy evaluation), P-eng (local model choice and latency on the target hardware), T (diagnosis classifier). G, P-ui and L follow patterns already present in the repo.

## Sources

Repo evidence (HIGH, read directly):
- `mens/runs/v99-harness-v2-{0_8b,2b,4b,9b,27b}/{run_summary,training_manifest,training_skip_stats,gate_receipt.harness,spoke_gates,suite_report.*}.json`; `mens/runs/v98-harness-4b{,-v2}/`
- `mens/config/eval-gates-harness-v98.yaml`, `eval-gates-harness-v99-*.yaml`, `eval-gates-rust-v103-2b.yaml`
- `crates/vox-populi/src/mens/gate_policy.rs`, `crates/vox-eval/src/corpus_stats.rs` (`min_detectable_difference`, `holm_reject`), `crates/vox-ml-cli/src/commands/mens/eval_gate/{check_run,policy}.rs`
- `crates/vox-corpus/src/tool_workflow_corpus.rs` (`classify_shell_safety_floor`), `crates/vox-corpus/src/training/spoke_roundtrip/verifiers_shell_mcp.rs`
- `crates/vox-gui/ui/src/components/surfaces/Console/ScriptoriumPromptEditor.tsx`, `crates/vox-orchestrator/src/models/select.rs`, `crates/vox-orchestrator-models/src/calibration.rs`, `crates/vox-redact/src/lib.rs`
- Planning: `mens-learner-compaction-v98/phases/582-*/582-SUMMARY.md`, `mens-all-spokes-all-sizes-v99/phases/586-*/586-SUMMARY.md`, `mens-spokes-and-prefix-eval-v97/phases/573-*/573-SUMMARY.md`, `mens-smart-tuning-pipeline-v115/DOUBT-RECONCILIATION.md`, `axis-harness-spokes-autocomplete-v117/MILESTONE-CONTEXT.md`
- Own computation (exact two-sided McNemar): 27B combined 20/30 p=0.203; 4B combined 31/13 p=0.0096; 24-item thresholds 6/0 p=0.031, 7/1 p=0.070, 5/0 p=0.0625. 7-suite family error 30.2%; 11 attempts at 2.5% each 24.3%.

External (MEDIUM; web-search digests, primary pages not re-fetched):
- Ziegler et al., "Productivity Assessment of Neural Code Completion", arXiv 2205.06537 - https://arxiv.org/abs/2205.06537
- Yang et al., "Rethinking Benchmark and Contamination for Language Models with Rephrased Samples", arXiv 2311.04850 - https://arxiv.org/abs/2311.04850
- Dietterich 1998, "Approximate Statistical Tests for Comparing Supervised Classification Learning Algorithms" - https://web.engr.oregonstate.edu/~tgd/publications/dietterich-approximate-statistical-tests-nc1998.pdf
- "When to Show a Suggestion? Integrating Human Feedback in AI-Assisted Programming", arXiv 2306.04930 - https://arxiv.org/abs/2306.04930
- GitHub Copilot inline-edit/ghost-text A/B (200 ms wait, progressive reveal), arXiv 2611.33314 - https://arxiv.org/pdf/2611.33314
- AI-assisted Code Authoring at Scale (latency tolerance), arXiv 2305.12050 - https://arxiv.org/pdf/2305.12050
- zsh-autosuggestions README (accept keys) - https://github.com/zsh-users/zsh-autosuggestions
- Rethinking Predictive Modeling for LLM Routing, arXiv 2505.12601 - https://arxiv.org/pdf/2505.12601 ; Lodestar online router, arXiv 2606.00946 - https://arxiv.org/pdf/2606.00946 ; Learning to Route LLMs from Bandit Feedback, arXiv 2510.07429 - https://arxiv.org/pdf/2510.07429
- Terminal-Bench, arXiv 2601.11868 - https://arxiv.org/abs/2601.11868 ; NL2Bash, arXiv 1802.08979 ; LLM-Supported Natural Language to Bash Translation (NAACL 2025), arXiv 2502.06858
- GitHub Docs, Actions billing and runner limits - https://docs.github.com/en/billing/concepts/product-billing/github-actions ; https://docs.github.com/en/actions/reference/usage-limits-billing-and-administration
- AI Incident Database report 1178 (Replit) and Gemini CLI incident - https://incidentdatabase.ai/cite/1178 (secondary reporting; details vary)

---
*Pitfalls research for: Axis harness spokes, honest gates and local-first prediction (v11.7)*
*Researched: 2026-12-11*
