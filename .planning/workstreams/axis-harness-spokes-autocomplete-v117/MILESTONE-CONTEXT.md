# Milestone v11.7 Context — Axis Harness: Honest Spoke Gates, Local-First Prediction & Any-Environment Spokes

**Gathered:** 2026-12-11 (new-milestone questioning + harness-failure investigation, adversarially reviewed)
**Workstream:** `axis-harness-spokes-autocomplete-v117` (parallel to v11.6 `public-release-v116`; v11.6 phases 650-661 untouched; this milestone's phases start at 662)

## Why this milestone exists

1. The user never got a clear answer for why the harness spoke "failed" in v9.9.
2. The user wants Claude-Code-style "auto guess / complete response" in Vox Axis, local-first.
3. The user wants the full set of spokes that lets the Axis harness work in any development environment, measurably, with room for training mishaps and pipeline improvements before a spoke is abandoned.

## Finding 1 — why the harness spoke failed (evidence, not guesswork)

Runs: `mens/runs/v99-harness-v2-{0_8b,2b,4b,9b,27b}`. Receipts: `gate_receipt.harness.json`, `spoke_gates.json`.

| Size | harness_combined base -> adapter (n=200) | McNemar gains/losses (item files) | Policy applied | Recorded result |
|---|---|---|---|---|
| 0.8B | 0.110 -> 0.440 | 73 / 7 | `eval-gates-harness-v98.yaml` | failed |
| 2B | 0.415 -> 0.580 | 53 / 20 | v98 | failed |
| 4B | 0.580 -> 0.670 | 31 / 13 (two-sided exact p=0.0096) | v98 | failed |
| 9B | 0.625 -> 0.735 | 34 / 12 | v98 | passed |
| 27B | 0.785 -> 0.735 | 20 / 30 | `eval-gates-harness-v99-27b.yaml` | failed |

Root causes:

- **Wrong policy (bookkeeping).** 0.8B/2B/4B/9B were gated on 2026-12-04 (12:38, 13:37, 17:30, 20:24 MST) with `eval-gates-harness-v98.yaml`, whose absolute floors (harness_combined ≥ 0.70, agent_episodes ≥ 0.75, skill_dispatch ≥ 0.916 …) match the **4B base** and were set on a 164-item composition, not the 200-item one (vox_native added). A 0.8B adapter that quadrupled its base can never clear a 4B floor. Size-calibrated `eval-gates-harness-v99-{size}.yaml` were committed 2026-12-04 02:25 (17951d6f9) and the size-aware resolver `resolve_spoke_policy_rel` (`crates/vox-populi/src/mens/gate_policy.rs`) landed 2026-12-05 01:56 (da8c04dbc). The runs were never re-gated. `run_gate.rs` `TRAINED_SPOKE_POLICIES` and `mens/config/domain-profiles.yaml` still name v98; the resolver overrides only through heuristics (directory prefix `v99-`, presence of `suite_report.vox_native.json`). The installed `vox-ml-cli` binary is from a different commit than `vox`.
- **The v99 size policies are too loose to be the fix (adversarial review).** They drop the per-group floors v98 had, disable McNemar on every suite except harness_combined (`max_mcnemar_p: 1.01`), set floors of 0.0 (0.8B patch_edit/skill_dispatch, 4B condense) and floors **below base** (4B agent_episodes 0.70 vs base 0.75, injection_resist, skill_dispatch, patch_edit; 0.8B injection_resist). Zero-gain suites "pass" (0.8B injection_resist 11/24 vs 11/24; 4B patch_edit 10/24 vs 10/24). Zero-base suites (base 0/20 condense) suggest the base cannot emit the format, so gains may be format-learning; an absolute floor cannot detect regression.
- **9B "pass" is under v98 only**, never under v99-9b, so "only 9B passed" mixed two regimes.
- **27B: real regression on agent_episodes (65/72 -> 47/72), but NOT on harness_combined** (gains 20 / losses 30, two-sided exact p≈0.20, not significant). The run is confounded, so this is not a capacity verdict: `capped: true`, only 44 optimizer steps of 2 configured epochs (16,414 s), LoRA alpha 8 vs 16 at other sizes (half the adapter scale), seq_len 1024. Gated under `eval-gates-harness-v99-27b.yaml` (written before the run).
- Separately, the v98 4B adapter (`mens/runs/v98-harness-4b`, seq 1536) passed its gate and is registered as the local `context_condense` candidate; the v99 v2 4B retrain used seq_len 1024, the same cap that produced the rejected v98-4b-v2.

Not the cause: the nightly "Harness Eval (Nightly Live)" #737 is a different system (cloud-model live harness eval, 1/12 tasks failing); its latest run (2026-12-11 09:11) is green.

## Decisions (user, 2026-12-11)

- **Prediction features:** next-prompt suggestion (greyed guess of the user's next message after each turn, Tab accepts), live ghost-text while typing in chat, suggested reply chips when the agent asks a question. Code FIM in editors is **out of scope** this milestone.
- **Engine:** local-first with cloud fallback. Local small model via the existing selector (`SelectionIntent::ide_autocomplete()` exists, `prefer_local: true`, but has no caller today); cheapest cloud tier only when no local model loads or latency exceeds budget.
- **Give-up rule:** 3 diagnosed attempts per spoke cell. Each failure is classified (gate/bookkeeping, data, hyperparameters, capacity limit); the next attempt must change the diagnosed cause; abandon after 3 attempts or a "capacity limit" diagnosis. Every attempt keeps a receipt.
- **New spokes:** Predict (completion), Shell & environment, Polyglot code, Router/triage.
- **Placement:** new parallel workstream v11.7.

## Existing surfaces to reuse

- Terminal ghost text: `crates/vox-gui/ui/src/components/surfaces/Console/ScriptoriumPromptEditor.tsx` + `terminalCompletions` (rule/history based).
- Chat: `crates/vox-gui/ui/src/components/surfaces/Chat/ChatSurface.tsx` (no prediction today).
- Model selection: `crates/vox-orchestrator/src/models/select.rs` (`ide_autocomplete`, `context_condense`, FIM flag).
- Gates: `vox mens eval-gate`, `crates/vox-populi/src/mens/gate_policy.rs`, `vox_eval::gate_state`, `mens/config/eval-gates-*.yaml`, spoke profiles in `mens/config/domain-profiles.yaml`, mixes `mens/config/mix-*.yaml`.
- Frozen suites: `mens/data/harness_suites/*.v1.jsonl`, `mens/data/agent_episodes/episodes.v1.jsonl`, `mens/data/rust_bench/items.v1.jsonl`; baselines `mens/runs/v99_baselines/`.

## Constraints

- Hosted CI is the gate; local verification is targeted (`cargo check -p`, `cargo nextest run -p`). Long training/eval runs in the background.
- Never pin cloud model versions; MENS revisions compete in the registry on the same axes as cloud models.
- All LLM calls go through `vox_actor_runtime::llm`. Glue is `.vox`, not new `.sh/.py`.
- GUI changes need Playwright visual stepper specs.
- HF publication only when the honest gate passes; `--no-hf-sync` for any exploratory gate run.
- Prediction must not send keystrokes off-machine unless the cloud fallback is enabled (privacy).
