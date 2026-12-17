# Architecture Research

**Domain:** MENS spoke gating + local-first chat prediction + multi-environment spokes, inside the existing Vox monorepo
**Milestone:** v11.7 (workstream `axis-harness-spokes-autocomplete-v117`, phases start at 662)
**Researched:** 2026-12-11
**Confidence:** HIGH for "what exists today" (read from source this session); MEDIUM for recommended designs (not prototyped)

Evidence tags: **[V]** verified in source/artifacts this session; **[R]** recommendation; **[?]** needs a decision or a check in the plan phase.

## Headline findings (read these first)

1. **Gate policy selection is spread over five places that disagree [V].** `TRAINED_SPOKE_POLICIES` (const in `run_gate.rs`), `domain-profiles.yaml` `eval_gate:`, `resolve_spoke_policy_rel` heuristics (dir prefix `v99-`, presence of `suite_report.vox_native.json`, `n >= 80`), `detect_run_size_slug` (falls back to **directory-name substrings**), and whichever `--policy` the operator passed. The const also names two retired profiles (`tool-selection`, `argument-generation`) that have no `eval_gate` in the YAML. New spokes will silently get **no per-spoke receipt** unless that const is edited.
2. **The "control" is whatever file is called `suite_report.<suite>.base.json` in the run dir [V].** `check_run.rs` trusts it; nothing in tracked code writes it (copied by hand/untracked script). Receipts record `inputs.suites: {}` and `datasets: []` (empty), so a receipt cannot prove which baseline or frozen item file it was judged against. For the 4B run I confirmed the run-dir `.base.json` is byte-identical to `mens/runs/v99_baselines/qwen35_4b/...`, so today it is *correct by discipline*, not by construction.
3. **`mens/runs/` is gitignored (0 tracked files) [V].** Receipts, frozen baselines (4.3 MB total for all five sizes) and any attempt history live only on one disk. CI and a second machine cannot verify any gate claim. Only `contracts/reports/mens-v99-all-size-baselines.json` (summary pointers) is tracked.
4. **Staleness is computed but never enforced downstream [V].** `vox_eval::gate_state::gate_state` correctly returns `needs_re_gate` on policy/adapter hash change, but (a) `spoke_gates.json` is a *snapshot written at gate time*, (b) `MensCatalog::mens_run_gate_status` (`vox-orchestrator/src/catalog.rs`) reads the stored `state == "passed"` string and never recomputes, (c) `assert_serve_preconditions` (`populi/dispatch.rs`) reads only the **ladder** `gate_receipt.json`, and (d) the GUI (`mens_run_reports.rs`, `MensTrainingView.tsx`) reads only the ladder receipt; `rg spoke_gates crates/vox-gui` returns nothing. A harness adapter gated "failed" under the wrong policy is invisible in Axis; a stale "passed" would still be admitted to routing.
5. **`MensTrainingView.tsx` ships hard-coded `INITIAL_LADDER` cells reading "TRAINED + GATED 96% pass@1" [V, lines ~329-440].** If any path renders these before/without `mens_ladder_status`, they are fabricated green. [?] confirm reachability in the GUI phase; the scorecard must never read from them.
6. **`SelectionIntent::ide_autocomplete()` is the wrong intent for chat prediction [V].** It is `TaskCategory::CodeGen` (strength-ranked toward code models) and the FIM flag lives on `ModelSelectionRequest.requires_fim`, not on the intent. Chat prediction needs its own intent (`chat_predict`), leaving `ide_autocomplete` for the deferred editor-FIM milestone.
7. **Spoke capability routing is hard-coded per spoke inside `score_for_intent` [V, select.rs ~1705]** (`caller_hint == "context_condense"` string checks). Every new capability (predict, router) would add another branch. Generalize once.

## Standard Architecture

### System overview

```
 SURFACES (L5)   Axis GUI (vox-gui + ui/)                    vox CLI / vox-ml-cli
                 ├ Loquela composer (ghost, chips)           ├ mens eval-gate / gate-status / attempt
                 ├ Models > Mens scorecard (new)             └ mens eval-spoke / train
                 └ Console (terminal ghost, existing)
                        │ Tauri IPC (host|daemon classes)              │
 RUNTIMES (L3)   vox-orchestrator-mcp  ── vox_predict_* tools (new) ───┤
                 vox-orchestrator  models::select (+ chat_predict, required_param)
                 vox-orchestrator  catalog::MensCatalog  (admission = gate state)
                 vox-actor-runtime llm::{llm_chat,llm_stream}  (the only LLM seam)
                 vox-populi        mens::gate_policy (rows, resolution)  ← gate SSOT code
                 vox-corpus        spoke kinds, mixes, harness_v98/…  (data builders)
                        │
 DOMAIN (L2)     vox-eval  gate_state, suite_report, + attempt_ledger (new, pure)
                        │
 CONTRACTS       mens/config/domain-profiles.yaml  eval-gates-*.yaml  mix-*.yaml
 (tracked)       mens/data/*_suites/*.v1.jsonl (frozen items)
                 contracts/mens/*.schema.json  contracts/reports/mens/** (ledger)
                 contracts/mens/frozen-baselines/** (new, tracked, ~0.3 MB/size)
 LOCAL ONLY      mens/runs/** (gitignored): receipts, spoke_gates.json, adapters
```

### Component responsibilities (new vs modified)

| Component | Status | Responsibility | Lives in |
|---|---|---|---|
| Frozen-baseline index | **NEW** | base_pin -> baseline dir + per-suite blake3 + frozen-item blake3; the only legal "control" source | `contracts/mens/frozen-baselines.v1.json` + `contracts/mens/frozen-baselines/<size>/suite_report.*.json` (promoted out of gitignored `mens/runs/v99_baselines`) |
| Relative policy fields | **MODIFIED** | `SuiteGate` gains non-inferiority/gain/zero-base fields (struct is `deny_unknown_fields`, so it must be extended deliberately) | `vox-ml-cli/.../eval_gate/policy.rs` (432 L) |
| Gate evaluation | **MODIFIED** | resolve control from index, verify hashes, write populated `inputs.suites`/`datasets` | `eval_gate/check_run.rs` (887 L, over god-object limit: add a sibling `check_relative.rs`, do not grow it) |
| Gate state | **MODIFIED** | `CurrentGate` gains `inputs_blake3`; new rule "receipt inputs differ -> needs_re_gate" | `vox-eval/src/gate_state.rs` |
| Policy resolution | **MODIFIED (shrinks)** | resolve by `domain-profiles.yaml` only; delete size-slug/dir heuristics; fail closed on missing base_pin | `vox-populi/src/mens/gate_policy.rs` |
| Spoke list | **DELETED** | `TRAINED_SPOKE_POLICIES` + `spoke_has_eval_artifacts` replaced by "profiles with `eval_gate`" and "policy's own `report_file`s exist" | `run_gate.rs` |
| `vox mens gate-status [--write]` | **NEW** | recompute every row's state from existing receipts + live policy/baseline hashes, no GPU, optionally rewrite `spoke_gates.json` | `vox-ml-cli/.../mens/` (new file) |
| Attempt ledger types + give-up rule | **NEW** | pure types, diagnosis enum, "3 diagnosed attempts / capacity-limit" state machine | `vox-eval/src/attempt_ledger.rs` |
| Attempt ledger data | **NEW** | one JSON per (spoke,size) cell | `contracts/reports/mens/spoke-attempts/<spoke>.<size>.v1.json` + schema `contracts/mens/spoke-attempt-ledger.v1.schema.json` |
| `vox mens attempt record\|status` | **NEW** | append an attempt from a run dir (reads receipts, never recomputes), enforce rule | `vox-ml-cli` |
| Scorecard (cross-spoke x size) | **NEW, derived** | pure function of ledger files + live gate rows; **not a committed file** | Tauri cmd + `MensSpokeScorecard.tsx` |
| Predict engine | **NEW** | `vox_predict_complete` MCP tool, budgets, fallback, cache | `vox-orchestrator-mcp/src/predict_tools.rs` + `chat_tools/chat/predict.rs` (mirror `compaction_condense.rs`) |
| `SelectionIntent::chat_predict()` + `required_param` | **MODIFIED** | selector entry for prediction; generic capability tag replaces `context_condense` string branch | `vox-orchestrator/src/models/select.rs` (1737 L: minimal diff only) |
| Axis ghost primitives | **NEW + refactor** | `GhostTextOverlay`, `useGhostRequest` (seq/debounce/abort) extracted from Scriptorium, then reused by Loquela | `crates/vox-gui/ui/src/components/ui/`, `lib/ghost/` |
| New spokes (predict, shell-env, polyglot, router) | **NEW data** | profile + mix + frozen suite + policy + scorer per spoke | `mens/config/`, `mens/data/<spoke>_suites/`, `eval_spoke_<x>.rs` |

## Q1. Gate redesign

### Today's real flow [V]

```
vox mens eval-gate --run-dir R [--policy P]
  P default -> eval-gates-ladder.yaml
  check_run(R, P) -> gate_receipt.json                       (ladder row)
  for (spoke, rel) in TRAINED_SPOKE_POLICIES  (const, 5 rows):
      skip unless claimed (adapter_card.spokes) or has_artifacts(hardcoded per spoke)
      rel' = resolve_spoke_policy_rel(R, ws, spoke, rel)     (heuristics -> v99-<slug> or v98)
      check_run(R, rel') -> gate_receipt.<spoke>.json
  spoke_gate_rows(R) -> iterate domain-profiles.yaml eval_gate (SECOND, independent resolution)
  spoke_gates.json written; auto_sync_plan_for_gate may publish to HF if overall_passed
```

Two independent resolutions (write path via const, read path via YAML) both call the same heuristic function with different default inputs; that is how v98 ended up recorded while v99 files existed. Note `gate_state` compares the receipt hash to the hash of the *resolved* policy, so once the heuristic flips, rows turn `needs_re_gate`, but the stored `spoke_gates.json` (e.g. `v99-harness-v2-4b`: harness row `failed`, policy v98) was written earlier and is never refreshed automatically. Also the ladder row there already says `needs_re_gate` (policy hash drift), which no UI surfaces.

### Recommended design [R]

**D1. One resolution path.** `domain-profiles.yaml` is the only spoke -> policy map. Delete `TRAINED_SPOKE_POLICIES`, `spoke_has_eval_artifacts`, `resolve_spoke_policy_rel`, `detect_run_size_slug`. `run_eval_gate` and `spoke_gate_rows` both call one `resolve_spoke_policy(profile, run) -> Result<ResolvedPolicy>`. Applicability = `adapter_card.spokes` claims OR the policy's own `suites.*.report_file` exist in the run dir. Retired `tool-selection`/`argument-generation` simply stop being gated (they are `retrieval_only`).

**D2. Size comes from the base pin, never from names.** `adapter_card.base_hf_id|base_model` (already written; `training_manifest.base_model` as second source) -> `size_of_pin` (exists in `hub_repo.rs`) -> frozen-baseline set. If neither file yields a pin, resolution returns an error and the gate **fails closed** with a message naming the missing field (never a path substring). Recorded in receipt `inputs.base_pin` (field exists, currently often null for old runs: those are `needs_re_gate`, not failed).

**D3. Policies become size-agnostic and relative to the frozen baseline.** One file per spoke (`eval-gates-harness.v2.yaml`, `eval-gates-rust.v2.yaml`) replaces the per-size `*-v99-<slug>.yaml` set (5 harness + 5 rust files, all with hand-copied absolute floors). Add to `SuiteGate` (and its schema):

| Field | Meaning | Closes finding |
|---|---|---|
| `max_group_regression_pp` | non-inferiority: no group may fall more than N pp below the *frozen base's own* group rate | 27B agent_episodes 0.903 -> 0.653 hidden by aggregate; floors below base |
| `min_gain_items` / `max_mcnemar_p` (kept, never `1.01`) | statistically real gain on the primary suite(s); secondary suites use non-inferiority instead of "disabled" | `max_mcnemar_p: 1.01` disables |
| `zero_gain_is_not_pass: true` | gains == 0 and losses == 0 on a blocking suite is `not_run` (non-discriminating), reusing gate_state rule 5 (`discriminating:false`) | 0.8B injection_resist 11/24 vs 11/24, 4B patch_edit 10/24 vs 10/24 |
| `zero_base: format_probe` | if base passes 0 items, the suite additionally needs a format-validity item group that the base can also be scored on; gain alone is labelled "format learning" in the row reason | base 0/20 condense |
| `min_pass_rate` | **removed from pass/fail**; see D4 | size-calibrated absolute floors |

**D4. Separate "the adapter helps" from "the adapter is good enough to deploy".** Gate pass/fail = relative claims only (D3). The absolute bar for a task lives where routing already looks: `BenchEvidence`/`ModelScore`/`intelligence_index` in the registry (`register_calibrated_mens_adapter`, `MensCatalog` -> `ServeablePassed`) and, for named capabilities, a `usable_for: [context_condense, ...]` list with `min_pass_rate` stored in the frozen-baseline index per suite (e.g. condense >= 0.35 absolute). So 0.8B can truthfully be "gate passed, usable_for: []" instead of being forced to fail a 4B-calibrated number or handed a floor of 0.0.

**D5. Hash-bound inputs.** Receipt `inputs.suites` (schema already allows an open object) is populated per suite: `{report_blake3, base_blake3, items_blake3, n}`; `inputs.datasets` lists the frozen item files. `CurrentGate` gains `inputs_blake3` (canonical hash of the *current* baseline index entry + frozen item files for that base pin); `gate_state` adds a rule between 2 and 3: receipt inputs differ -> `needs_re_gate` ("baseline/items changed"). The control is loaded from the tracked index and hash-verified; a run-dir `.base.json` is accepted only if it hashes equal to the index (otherwise the row says "control mismatch", state `failed`, not silently trusted).

**D6. Freeze baselines where CI can see them.** Promote `suite_report.<suite>.json` (no `*.ckpt.jsonl`) from `mens/runs/v99_baselines/<size>/` to `contracts/mens/frozen-baselines/<size>/` and add `contracts/mens/frozen-baselines.v1.json` (base_pin, decode config, per-file blake3; supersedes the summary-only `contracts/reports/mens-v99-all-size-baselines.json`). Cost ~0.3 MB per size (440 KB for 4B incl. ckpt jsonl). [?] User decision: tracked in-repo (recommended; small, makes `vox ci` able to validate) vs. HF dataset. New frozen suites (predict/shell/polyglot/router) get their baselines captured the same way before any training.

**D7. Staleness materialization and enforcement.**
- `vox mens gate-status [--run-dir R | --all] [--write]` recomputes every row with live hashes (pure file IO, ~ms) and rewrites `spoke_gates.json`. `--write` is the "trigger re-gating" primitive: rows come out `needs_re_gate` and the CLI prints the exact `vox mens eval-gate --run-dir R` command per row. Because check_run only reads existing suite reports, re-gating the five `v99-harness-v2-*` runs needs **no GPU**.
- Enforcement points that must consult state, not stored strings: `assert_serve_preconditions` (use the per-spoke row for the spoke being served), `MensCatalog::mens_run_gate_status` (admit only `state == passed` rows after a live recompute). `vox-orchestrator` has an optional `vox-populi` dep behind the `runtime` feature, so the catalog can call `vox_populi::mens::gate_policy::spoke_gate_rows` without a new crate edge. [?] verify the feature wiring in the plan phase; if it does not hold, fall back to "catalog treats a `spoke_gates.json` older than its receipts/policy files as not passed" and do **not** add a crate edge (crate-edge exceptions are user-authorized only).
- HF auto-publish: re-gating under a new policy with `overall_passed` would trigger `PublishAndRefresh`. Re-gate runs for diagnosis must set the HF-sync env to off (`HF_SYNC_ENV`, see `hub_sync`); milestone constraint already says `--no-hf-sync` for exploratory gates.

**D8. Contracts to touch.** `contracts/mens/gate-receipt.v2.schema.json` (`inputs.suites` is `object`: additive, no bump); `spoke-gate-state.v1.schema.json` has `additionalProperties:false` on rows (it feeds "phase 339 model cards v2 and 340 local selector"): add optional `reason_code` and `attempt` fields => bump to `v2` and update the model-card facts in `vox-populi/src/mens/hub_card/*`. Also `contracts/mens/spoke_gates.v1.schema.json` (second schema with similar name) [?] confirm which one the publisher stages.

### Re-gate fallout to expect [V from artifacts]
Re-evaluating the existing 0.8B/2B/4B/9B harness runs under D3 should flip 0.8B/2B/4B to a *real* pass on harness_combined (McNemar gains/losses 73/7, 53/20, 31/13) and expose the weak secondary suites; 9B passes; 27B stays failed (20/30). Treat the result as the data for the ledger's first attempt row, not as a goal.

## Q2. Retry ledger and scorecard

### Placement [R]
- **Ledger = tracked, per-cell JSON**, `contracts/reports/mens/spoke-attempts/<spoke>.<size>.v1.json` (directory `contracts/reports/mens/` already exists for eval-matrix). Per-cell files, not one JSONL: parallel worktrees training different sizes then never touch the same file (the AGENTS.md "union-merge is only safe for append-only registries" warning applies to one big file). `mens/runs/` is the wrong home (gitignored, per-machine).
- **Scorecard = derived view, no committed artifact.** A `scorecard()` pure fn in `vox-eval::attempt_ledger` joins ledger cells + live `SpokeGateRow`s. Do not add a generated file (it would need an `ssot-autoregen` generator and drift gate for no reader). Name collision to avoid: `contracts/reports/mens-spoke-scorecard.v1.json` already exists and is the synthetic 5-task spoke-roundtrip scorecard (`mens_spoke_scorecard_v1`); call the new thing "spoke x size cell status".
- Type/rule code in `vox-eval` (L2, pure, already hosts `gate_state` and `suite_report`); CLI in `vox-ml-cli` (L3 binary); GUI reader a new `host`-class command module (`mens_cells.rs`) because `mens_run_reports.rs` is 1383 lines. Add the module row to `contracts/gui/command-backends.v1.yaml` (`class: host`, `surfaces: [mens]`; CI `gui-catalog-parity`).

### Record shape
```
cell: { spoke, size, base_pin, frozen_baseline_blake3, status, attempts[] }
attempt: { n, run_dir, adapter_sha256, receipt_blake3, gate_state_at_record,
           outcome{primary_suite, base, adapter, gains, losses, p}, 
           diagnosis{class: gate_bookkeeping|data|hyperparams|capacity_limit, evidence, 
                     changed_cause: <what differs from attempt n-1>}, recorded_at }
status: open(n/3) | passed | abandoned(capacity_limit|exhausted) | needs_re_gate
```
Rule engine (pure, unit-tested): attempt n+1 is refused unless `diagnosis.changed_cause` is non-empty and differs from the previous attempt's cause class; `gate_bookkeeping` failures do **not** consume an attempt (a re-gate is attempt-neutral, matching "wrong policy" finding); `capacity_limit` abandons immediately; 3 consumed attempts abandons. `attempt record` reads the receipt and refuses to record `outcome` from a receipt whose `gate_state` is `needs_re_gate` (can't diagnose a stale gate).

### GUI surfacing [R]
New `Models/MensSpokeScorecard.tsx` (do not grow the 2849-line `MensTrainingView.tsx`): matrix rows = spokes, cols = 0.8B/2B/4B/9B/27B, cell = glyph for the four canonical `GateState`s + `attempts n/3` + diagnosis class tooltip; drill-down lists attempts with the McNemar line. Data via Tauri `mens_spoke_cells` (host class). Mount inside the existing `mens` view tab, not a new surface (avoids `surface-registry.v1.yaml` + 32-surface catalog churn and the AGENTS.md cross-repo doc/tour sync). Replace the hard-coded `INITIAL_LADDER` fake-green cells with `not_run` placeholders [?]. Playwright visual stepper required (`installTauriMockRich` extension for `mens_spoke_cells`); screenshots to `review-bundle/latest/` only (not committed).

## Q3. Prediction (local-first, cloud fallback)

### Surfaces and what exists [V]
- Composer is `Loquela.tsx` (2153 L, owns `text` state, slash/@ popovers, chips); `ChatSurface.tsx` (2034 L) only receives it as a `composer` prop. **Neither file should grow materially**: prediction lands as a hook + small components with <= ~20 lines wired into Loquela.
- Terminal ghost (`ScriptoriumPromptEditor.tsx`, 437 L): mirror layer (`aria-hidden` div under the textarea) renders tokens + `<span data-testid="ghost">`; async `resolveTerminalCompletions` guarded by `reqSeqRef` (stale-drop) after a 10 ms debounce; accept = Tab or ArrowRight at end of line; `aria-autocomplete="inline"`.
- Chat turns already go `Tauri chat_turn -> BackendCalls::call_tool("vox_chat_message") -> orchestrator-mcp` (local in-process or remote `vox serve`), classed `daemon` in `command-backends.v1.yaml`.
- The model-call precedent for "local spoke model, bounded, deterministic fallback" is `compaction_condense.rs`: `select::select(&SelectionIntent::context_condense(), &registry)` -> `route_policy::privacy_allows_model_for_mode` -> `model_spec_to_llm_config` (temp 0, tight `max_tokens`/`timeout_ms`, `telemetry_skip_interaction`) -> `vox_actor_runtime::llm::llm_chat` -> on any failure a deterministic result. Prediction copies this shape exactly.

### Data flow [R]

```
 Loquela textarea ─onChange─▶ usePredictiveDraft(session, text, lastTurn)
        ▲  accept(Tab/→)           │ 1. prefix-extension cache hit? (typed chars == head of shown ghost → trim, no call)
        │                          │ 2. else debounce ~120 ms, bump seq, abort previous in-flight
   GhostTextOverlay                ▼
   (shared w/ Scriptorium)   invokeCmd('predict_complete', {session_id, kind, draft, request_id})
                                   │  Tauri cmd (new `predict.rs`, class: daemon) holds PredictState{inflight: AbortHandle}
                                   │  new call aborts old one; tokio::select! on a cancel token
                                   ▼  BackendCalls::call_tool("vox_predict_complete", …)   (local or remote Axis)
                       orchestrator-mcp  predict_tools.rs ─▶ chat_tools/chat/predict.rs
                          kind ∈ {next_prompt, live_ghost, reply_chips}
                          ctx = last N turns (token-capped) + draft; PRIVACY: prediction never uses KB/tools
                          select(chat_predict()) + local-only unless predict.cloud_fallback=true
                          ├ local hit: llm_chat(max_tokens≈32, temp 0, stop "\n", timeout ≈ 400-800 ms local)
                          ├ miss/timeout/no local model & fallback enabled: cheapest cloud tier via the SAME seam
                          └ else: None (UI shows nothing; never blocks, never errors visibly)
                          post-filter: strip, drop if empty/echo of draft/contains secrets pattern, cap length
                                   ▼
                          {text, model_id, source: local|cloud, latency_ms, request_id}
```

### Decisions
- **New intent, not `ide_autocomplete`.** Add `SelectionIntent::chat_predict()` (axes FAST, complexity 2, `caller_hint: "chat-predict"`, `prefer_local: true`, tiny `max_cost_usd_per_call`, `TaskCategory` that does not bias toward code strength, plus `with_latency_critical(true)` on the request). Leave `ide_autocomplete()` untouched for future FIM.
- **Generalize the capability tag.** Add `required_param: Option<&'static str>` to `SelectionIntent` (matches against `ModelSpec.supported_parameters`, the mechanism the registry already uses for `context_condense`/`fim`). Replace the `caller_hint == "context_condense"` block in `score_for_intent` with the generic check (existing `select_tests.rs` context_condense test is the regression guard). `register_calibrated_mens_adapter` already maps string `per_spoke_scores` keys to `supported_parameters` (precedent: `"context_condense"`); add `"predict"` and `"router"` keys there instead of extending the closed `SpokeKind`/`OrganicSpokeKind` enums, which the 5-/8-spoke flywheel ratchets pin.
- **Cancellation is two-layered.** UI: seq-id stale-drop (the Scriptorium pattern) so a late reply can never paint. Backend: latest-wins `PredictState` abort in the Tauri command (drop the future; for remote Axis that drops the HTTP request). Do not build a general cancellation framework; `llm_chat` already returns `ActivityResult::Cancelled` and takes a timeout.
- **Caching, cheapest first:** (1) client prefix-extension cache (typing the suggested characters trims, no call); (2) per-turn memo: `next_prompt` and `reply_chips` are computed **once per completed assistant turn** (event-driven prefetch after turn-complete, keyed `(session_id, turn_id)`), not per keystroke; (3) server LRU keyed by `(model_id, hash(context tail, draft))`; (4) local KV-prefix reuse in the serving layer (benchmarked in `contracts/reports/mens-prefix-kv-benchmark-v97.json`); that is an optimization to consider after measuring, not a v1 dependency.
- **Reply chips: deterministic first.** If the assistant message ends in a question with enumerated options (`A)/B)`, yes/no, or an approval card/`ChatTurnEvent`), extract chips without a model; call the model only when options are open-ended. Same "deterministic fallback" principle as condense.
- **Privacy default.** Draft text leaves the machine only when `predict.cloud_fallback` is on (default off); reuse `inference_privacy_local_only_from_env` + `privacy_allows_model_for_mode`. Add the setting key in the config SSOT (`vox-llm-config`/`vox-config` registry, not an ad hoc env read) and a Settings toggle. Telemetry: `telemetry_skip_interaction: true`, log only `{kind, source, latency_ms, accepted}` (acceptance rate is the product metric and the Predict-spoke reward signal; never log draft text).
- **Where code goes (per where-things-live.md):** MCP tool = `crates/vox-orchestrator-mcp/src/predict_tools.rs`, registered in `dispatch.rs`, with a row in `contracts/operations/catalog.v1.yaml` (`mcp.exposure`, `side_effect_class: none`; gate `vox ci operations-sync --target mcp`); chat-side logic next to `compaction_condense.rs`; Tauri wrapper `crates/vox-gui/src/commands/predict.rs` + `generate_handler!` + `command-backends.v1.yaml` row (`class: daemon`, `surfaces: [chat]`). Add the row to `where-things-live.md` in the same PR (house rule).
- **Shared UI with the terminal.** Extract from `ScriptoriumPromptEditor.tsx` (a) `GhostTextOverlay` (mirror layer + ghost span + a11y attrs), (b) `useGhostRequest` (debounce + seq stale-drop + abort), (c) `isGhostAcceptKey` (Tab / ArrowRight at end). Scriptorium is migrated first, with its existing `ScriptoriumPromptEditor.test.tsx`/`terminalCompletions.test.ts` as the behavior-preserving guard; Loquela becomes the second consumer. The terminal keeps its rule/history completion source; only the chrome is shared. Risk [?]: Loquela's textarea may not be mirror-layer based; the UI-SPEC step must inspect it before committing to the overlay approach (fallback: ghost rendered as a trailing absolutely-positioned span measured from the textarea's caret metrics).
- **Spoke vs engine are separable.** The engine (tool, intent, UI, fallback, metrics) works with any small local or base model on day one. The trained **Predict spoke** only needs to win the registry's selection once it passes an honest gate; it must not be on the critical path of shipping the feature.

## Q4. New spokes

Pattern per spoke = **profile row + mix + frozen suite + relative policy + scorer + (optionally) registry tag**. Because `spoke_gate_rows` iterates `domain-profiles.yaml` profiles that carry `eval_gate`, a new profile appears in the matrix automatically once D1 removes the hard-coded const. Follow the `context_condense` precedent for registry admission (string key -> `supported_parameters`).

| Spoke (profile key) | Mix / data | Frozen suite (tracked) | Oracle (deterministic) | Control | Registry/selector hook |
|---|---|---|---|---|---|
| **predict** | `mix-predict.yaml`; lanes from real chat transcripts (scrubbed) + synthetic turn pairs; short `seq_len` (<=512), `ce_last_k` over the suggestion only | `mens/data/predict_suites/{next_prompt,live_ghost,reply_chips}.v1.jsonl` | first-k-token / normalized-prefix match, chrF-style similarity thresholded to a binary `SuiteItem`; groups by kind; **latency is a separate blocking gate** (p95 decode ms from the serving harness) because `SuiteReport` is pass/fail only: add a small `latency:` policy block and `check_latency.rs` | base model, same decode config | key `"predict"` -> `supported_parameters: ["predict"]`; `chat_predict().required_param = "predict"` (soft preference, not hard filter, so base small models still serve) |
| **shell-env** (name distinct from `structured_shell`) | `mix-shell-env.yaml`; env-fact conditioned prompts (OS, shell, cwd listing, tool availability) -> command | `mens/data/shell_suites/*.v1.jsonl` by group `pwsh|bash|zsh|nu|git|pkg` | parse validity + `classify_shell_safety_floor` + `vox shell check` exec-policy + dry-run against a fixture dir; no live execution of model output outside a temp sandbox | base | maps onto existing `SpokeKind::StructuredShell` strengths (Parsing) |
| **polyglot** | `mix-polyglot.yaml`; extends the existing `mix-ui-interop.yaml` + `polyglot_ui_interop_bench` precedent (note: `v11-ui-interop-9b` run exists but there is **no `ui-interop` profile** in domain-profiles.yaml; reconcile naming instead of adding a third) | `mens/data/polyglot_suites/*.v1.jsonl` groups per language | parse (language-appropriate parser) + tiny unit-test execution per item; keep per-language `min_problem_count` so a group can't pass on n=3 | base | none initially |
| **router** | `mix-router.yaml`; labelled `(prompt, context) -> {task_category, complexity 1-10, lane, tier}` from orchestrator telemetry + `lane:` triggers | `mens/data/router_suites/*.v1.jsonl` | exact-label accuracy + **cost-regret** (picked tier vs cheapest sufficient tier) | **the existing deterministic classifier**: `planning/orient.rs::classify_task_category` and `attention/routing.rs::classify_tier`; the "control" slot of the policy must allow `heuristic:<id>` as well as `base_model` | see below |

Notes:
- Profile triggers: `LANE_DOMAIN_TABLE` in `vox-populi/.../domain_router.rs` is a const mirror of `router.triggers` with parity tests. Predict/router are intent-invoked, not lane-routed: give them no `router.triggers`, so the const need not grow. shell-env/polyglot may add lanes; update the const and its parity test in the same commit.
- `eval_spoke.rs` (1787 L) owns a closed `SpokeEvalSuite` enum; add scorers in new files (`eval_spoke_predict.rs`, ...) and one enum arm each; do not extend the monolith's bodies.
- Frozen suites are small tracked JSONL (as `harness_suites/` are). Leakage gate (`eval_gate/leakage.rs`) must be told about each new suite directory so the n-gram overlap check covers it; otherwise "frozen" suites can leak from the new mixes.
- Train data builders go in `vox-corpus` (`corpus/` modules, as `harness_v98/`, `v11_spoke_corpora.rs`); do not add `.py` glue; orchestration of data/training runs is `.vox` under `scripts/mens/`.

### Router -> `models::select`
Today routing has two heuristic classifiers (`classify_task_category` keyword rules, `classify_tier`) and the selector consumes `SelectionIntent{task, complexity 1-10, axes, prefer_local, ...}`. The Router spoke is a learned replacement for those classifiers producing exactly those fields:

```
prompt+ctx ─▶ Router (local small model, key "router", bounded like condense)
              ├ ok & confidence >= θ : {task, complexity, tier_hint, spoke_lane}
              └ else / disabled     : classify_task_category + classify_tier (unchanged behavior)
         ─▶ SelectionIntent::for_task(task){complexity, required_param: lane's capability, prefer_local}
         ─▶ models::select (clutch/risk/cost policy unchanged)
```
The Router never picks a model id. It fills the intent; `select` still owns cost/privacy/clutch/health. This keeps "MENS revisions compete on the same axes as cloud models" and the no-vendor-hostname rule intact, and the deterministic fallback means Router regressions degrade to today's behavior. Gate for Router is "beats the heuristic on accuracy without increasing cost-regret", not "beats the base LLM". Wire it behind a flag and A/B via the existing `SelectionDecisionEvent` telemetry before making it default.

## Recommended project structure (additions only)

```
mens/config/
  eval-gates-harness.v2.yaml  eval-gates-rust.v2.yaml          # size-agnostic, relative
  eval-gates-{predict,shell-env,polyglot,router}.yaml
  mix-{predict,shell-env,polyglot,router}.yaml
  domain-profiles.yaml                                        # + 4 profiles; eval_gate repointed
mens/data/{predict,shell,polyglot,router}_suites/*.v1.jsonl   # frozen, tracked
contracts/mens/
  frozen-baselines.v1.json  frozen-baselines/<size>/suite_report.*.json
  spoke-attempt-ledger.v1.schema.json  spoke-gate-state.v2.schema.json
contracts/reports/mens/spoke-attempts/<spoke>.<size>.v1.json
crates/vox-eval/src/attempt_ledger.rs                         # pure
crates/vox-populi/src/mens/gate_policy.rs                     # shrinks
crates/vox-ml-cli/src/commands/mens/{gate_status.rs,attempts.rs,eval_gate/check_relative.rs,eval_gate/check_latency.rs,eval_spoke_*.rs}
crates/vox-orchestrator-mcp/src/predict_tools.rs  chat_tools/chat/predict.rs
crates/vox-gui/src/commands/{predict.rs,mens_cells.rs}
crates/vox-gui/ui/src/{components/ui/GhostTextOverlay.tsx,lib/ghost/useGhostRequest.ts,lib/prediction/usePredictiveDraft.ts,components/surfaces/Models/MensSpokeScorecard.tsx}
```
No new crates are required, so no `layers.toml` rows and no crate-edges exceptions.

## Patterns to follow

1. **Hash-bound receipts, state recomputed not stored.** Treat `spoke_gates.json` as a cache; every consumer that makes a decision (serve, registry admission, publish, GUI) goes through `gate_state` with live hashes.
2. **Bounded model call with deterministic fallback** (`compaction_condense.rs`): selection -> privacy check -> `llm_chat` with budget -> fallback. Predict and Router copy it.
3. **Tag-based capability routing** via `supported_parameters` (not enum growth, not name sniffing).
4. **Pure rule engine + thin IO** (`gate_state`, attempt ledger): unit-test the rules in `vox-eval`; CLI/GUI only read/write files.

## Anti-patterns to avoid

- **Directory names as data** (`-4b`, `v99-` prefixes). Always read `adapter_card`/`training_manifest` pins.
- **Per-size absolute floors in gate policy.** They conflate "helps" with "deployable" and caused both the false failures (0.8B vs 4B floor) and the false passes (floor 0.0 / below base).
- **`max_mcnemar_p: 1.01` and zero-gain "passes".** A disabled test is not a gate.
- **Growing god files** (`select.rs` 1737, `check_run.rs` 887, `eval_spoke.rs` 1787, `MensTrainingView.tsx` 2849, `Loquela.tsx` 2153, `mens_run_reports.rs` 1383). Add sibling files; keep edits to registrations/one-liners.
- **Trusting `mens/runs` content as evidence in CI.** It is gitignored; anything CI must check is promoted to `contracts/`.
- **Reusing `ide_autocomplete()` for chat** or adding a fifth hard-coded `caller_hint` string branch.
- **Closed-enum spoke growth** (`SpokeKind`/`OrganicSpokeKind`) for new spokes.

## Dependency-aware build order

```
A  Gate honesty core ──┬─▶ B  Attempt ledger + CLI ──▶ C  Scorecard in Axis
 (blocks every spoke)  │
                       ├─▶ D  Prediction engine + UI (base/local small model; parallel with B/C)
                       │        └─▶ E  Predict spoke (needs A; uses D's metric + harness)
                       └─▶ F  Spoke tracks, each needs A+B: shell-env, polyglot  ──▶ G  Router spoke ─▶ H  Router wired to select
```

| Phase | Scope | Why here |
|---|---|---|
| **662 / A1** Resolution + determinism | One resolver from `domain-profiles`; delete const + heuristics; base_pin fail-closed; `gate-status [--write]`; tests (mutation-proven: break resolver, test must fail) | Every later cell depends on a trustworthy policy choice |
| **A2** Frozen baselines + hash-bound inputs | Promote baselines to `contracts/mens/`; index; populate receipt `inputs.suites`; `CurrentGate.inputs_blake3`; `needs_re_gate` rule | Staleness/re-gate needs inputs to hash |
| **A3** Relative policy schema + v2 policies + re-gate v99 runs | Extend `SuiteGate`; write harness/rust v2; re-gate 5+ runs (no GPU, HF sync off); enforce at serve + catalog | Produces the honest first-attempt facts (and answers the user's original "why did it fail" with data) |
| **B** Ledger | `attempt_ledger.rs` rules, schema, `vox mens attempt record/status`; seed harness cells (incl. 27B diagnosis task: epochs/LR/rank/seq_len candidates, 4B retrain at seq 1536 vs 1024) | Needs A3 outputs; defines the 3-attempt discipline before more training |
| **C** Scorecard UI | `mens_spoke_cells` host command, `MensSpokeScorecard.tsx`, Playwright stepper, remove fake `INITIAL_LADDER` greens | Reader of A+B; GUI invariants require visual specs |
| **D1** Selector prep | `chat_predict()`, `required_param` generalization (+ condense regression test) | Smallest diff, unblocks D2 and Router |
| **D2** Engine | `vox_predict_complete` + catalog row + Tauri cmd + budgets/fallback/privacy toggle | Independent of A (can run in parallel with B/C) |
| **D3** UI | Extract ghost primitives (Scriptorium first), `usePredictiveDraft`, next-prompt, live ghost, reply chips; Playwright | Needs D2 contract; can mock IPC |
| **E** Predict spoke | profile/mix/suite/policy/latency gate; train under ledger rules | Needs A (honest gate) and D (acceptance metric, serving harness) |
| **F** shell-env, polyglot | profile+mix+suite+scorer each; baselines captured **before** training | Need A+B; independent of each other, parallelizable |
| **G/H** Router | suite with heuristic control, then wire into intent construction behind a flag | Needs `heuristic:` control support (A3 extension), D1, and a trained spoke from the ledger discipline |

Order rule: **no spoke is trained before its frozen suite, baseline and relative policy exist and `gate-status` shows `not_run` (not an error) for it.**

## Scalability considerations

| Concern | Now (5 sizes x ~4 spokes) | 10 spokes x 5 sizes | Notes |
|---|---|---|---|
| Gate state recompute | file IO + 1 hash per row, ms | ~50 rows, still ms | `--all` walks `mens/runs/*` |
| Ledger files | 20 cells | 50 files | per-cell files avoid merge conflicts |
| Frozen baselines in git | ~1.5 MB | ~5 MB | revisit (HF dataset) only if >10 MB |
| Prediction QPS | 1 user, keystroke-rate | n/a (local) | debounce + abort bound it; cloud fallback off by default |

## Open questions for the plan phase
- [?] Track frozen baselines in-repo (recommended) or on HF? User-authorized (adds ~1.5 MB; new `contracts/` files).
- [?] `vox-orchestrator` -> `vox-populi` call for live recompute: confirm it compiles under the `runtime` feature the catalog is built with; otherwise use the mtime/hash fallback (no new crate edge).
- [?] Which of `spoke-gate-state.v1` / `spoke_gates.v1` schemas the HF publisher actually stages (two similarly named files).
- [?] Whether Loquela's textarea can host the shared overlay (UI-SPEC check).
- [?] Name for the shell spoke (`structured_shell` already exists as a `SpokeKind`); and reconcile the orphaned `ui-interop` mix/run with the new `polyglot` profile.
- [?] The installed `vox-ml-cli` binary is from a different commit than `vox` (per milestone context): A-phase verification must run the freshly built binary via the build broker, never the PATH binary, or re-gates will again use stale logic.

## Sources (all in-repo, read this session)
- `crates/vox-ml-cli/src/commands/mens/eval_gate/{run_gate,check_run,policy,baseline,mod}.rs`
- `crates/vox-populi/src/mens/gate_policy.rs`, `hub_repo.rs` (`size_policy_slug`), `tensor/domain_router.rs`
- `crates/vox-eval/src/{gate_state,suite_report}.rs`
- `mens/config/{domain-profiles,eval-gates-harness-v98,eval-gates-harness-v99-4b,mix-harness}.yaml`, `contracts/mens/*.schema.json`, `contracts/reports/mens-v99-all-size-baselines.json`
- `mens/runs/v99-harness-v2-4b/{gate_receipt.harness.json,spoke_gates.json}`, `mens/runs/v99_baselines/qwen35_4b/*` (byte-compared `.base.json`)
- `crates/vox-orchestrator/src/{catalog.rs,models/select.rs,models/registry/mens_spoke_routing.rs}`; `crates/vox-ml-cli/.../populi/dispatch.rs` (`assert_serve_preconditions`)
- `crates/vox-orchestrator-mcp/src/chat_tools/chat/compaction_condense.rs`; `crates/vox-actor-runtime/src/llm/*`
- `crates/vox-gui/src/commands/{chat_turn,mens_run_reports,mens_serve}.rs`, `contracts/gui/command-backends.v1.yaml`
- `crates/vox-gui/ui/src/components/surfaces/{Console/ScriptoriumPromptEditor,Loquela/Loquela,Chat/ChatSurface,Models/MensTrainingView}.tsx`
- `docs/src/architecture/{where-things-live.md,layers.toml}`, `docs/agents/governance.md`
