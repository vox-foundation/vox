# Phase 662: Honest Relative Gate & v99 Harness Re-Gate - Research

**Researched:** 2026-12-11
**Domain:** MENS spoke gating (Rust: vox-eval, vox-ml-cli, vox-populi, vox-orchestrator, vox-gui)
**Confidence:** HIGH for code facts and Spike S3 numbers; MEDIUM for the design recommendations (not prototyped)

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

#### Gate numbers (pre-registered; commit before any receipt they judge, never tune afterwards)
- Primary suite: two-sided exact McNemar against base, alpha 0.05; requires at least 80% power to detect a +0.12 gain, else INCONCLUSIVE.
- Guard suites with n >= 100: non-inferiority (`paired_ni`) with margin 0.10.
- Suites with n < 100: diagnostic only, with a Holm-corrected regression screen.

#### Verdict rules
- PASS = primary significantly better AND no guard suite fails non-inferiority AND no Holm-significant regression.
- FAIL = primary significantly worse OR any side suite shows a significant drop (the 27B agent_episodes drop 65/72 -> 47/72 must FAIL it).
- Otherwise INCONCLUSIVE, which never counts as PASS.
- Absolute usability scores are reported but do not affect the verdict.

#### Stale, failing or inconclusive adapters
- Serve, plugin catalog and Axis keep using them but show a clear warning.
- Block Hugging Face publication and any new registration as a candidate until PASS.
- This includes the already-registered v98 4B context_condense candidate: warn, do not remove it.

#### Re-judging the v99 harness adapters
- Re-gate from the saved per-item answers (no GPU, no re-inference). Receipts record that outputs came from the earlier scorer commit.
- One recorded batch, HF sync off (`--no-hf-sync`).

### Claude's Discretion
Policy file schema, linter wiring, `gate-status` output format, where the gate math lives inside the existing crates.

### Deferred Ideas (OUT OF SCOPE)
None.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Description (short; full text in REQUIREMENTS.md) | Research support |
|----|-----------|------------------|
| GATE-01 | Policy resolves from domain-profiles.yaml + base pin only; fail closed; delete per-size YAMLs, `TRAINED_SPOKE_POLICIES`, path heuristics | Code map; Pattern 2 |
| GATE-02 | Paired exact McNemar primary, NI guards, Holm screen on small suites | Pattern 1; existing functions |
| GATE-03 | PASS/FAIL/INCONCLUSIVE with exact power | `mcnemar_power` already exists; Blocker B1 |
| GATE-04 | Policy linter | Pattern 4; Pitfall 3 |
| GATE-05 | Tracked frozen baselines; hash-bound receipts | Pattern 3; data audit |
| GATE-06 | `gate-status`; serve/catalog/GUI flag | Placement decision; Pattern 5 |
| GATE-07 | Base-vs-base null control | Validation Architecture |
| GATE-08 | One-batch re-gate of five v99 harness adapters + postmortem | Spike S3; Pattern 6 |
</phase_requirements>

## Summary

The v99 per-item files are sufficient to re-gate all five sizes with no inference: every size has adapter and base reports for seven suites with matching, unique item ids; the run-dir `.base.json` files are byte-identical to `mens/runs/v99_baselines/`; ids match the tracked item files; decode settings are identical everywhere; all five `adapter_card.json` files carry a base pin, and their `adapter_sha256` matches the weights. Spike S3 gives PASS for 0.8B, 2B, 4B, 9B and FAIL for 27B, **provided** the power requirement is computed from a pre-registered discordance rate (Blocker B1).

No new crates, crate edges or dependencies are needed. The statistics already exist in `vox-eval` (`mcnemar_exact_p`, `holm_reject`, `paired_difference_ci`/`ni_verdict`, and an exact power function `mcnemar_power` with a brute-force oracle test). The gate-state reader should stay in `vox-populi/src/mens/gate_policy.rs`, moved from the `mens-hf-hub` feature to `mens`, so `vox-orchestrator` (which already enables `vox-populi/mens`) can call it and `vox-gui` can reach it through `vox-orchestrator`.

**Primary recommendation:** add a pure `vox-eval/src/relative_gate.rs`, one `eval-gates-harness.v2.yaml`, tracked baselines with an index, and write the relative verdict only to `gate_receipt.harness.json` (never to the root `gate_receipt.json`, which hard-blocks serve).

## Blockers and conflicts (resolve before or during planning)

### B1. "80% power to detect +0.12" is undefined without a discordance rate (user decision)

Power of McNemar depends on the share of discordant items (psi = gains rate + losses rate), which the user decision does not fix. Computed at n=200, effect +0.12, two-sided alpha 0.05 [VERIFIED: scratch enumeration, matched by full trinomial brute force]:

| psi used | Source of psi | 0.8B | 2B | 4B | 9B | 27B |
|---|---|---|---|---|---|---|
| observed per run (0.40 / 0.365 / 0.22 / 0.23 / 0.25) | the data being judged | 0.738 -> INCONCLUSIVE | 0.780 -> INCONCLUSIVE | 0.953 PASS | 0.943 PASS | 0.922 (FAIL anyway) |
| 0.30 fixed | design value | 0.861 | 0.861 | 0.861 | 0.861 | 0.861 |
| 0.18 fixed (gain .15 / loss .03, research/STACK.md row) | design value | about 0.98 | about 0.98 | about 0.98 | about 0.98 | about 0.98 |

Power at n=200 is at least 0.80 only if psi <= 0.349. Using observed psi would call 0.8B (73 gains, 7 losses, p=5.8e-15) INCONCLUSIVE.

**Recommendation:** pre-register `design_discordance: 0.30` in the policy (conservative; needs n >= 172), gate on that, and print observed-psi power as an informational line. Note that this value is being chosen after the results were seen, so the user should approve it explicitly before the policy commit. research/STACK.md line 297 says "from the observed discordance"; that advice is wrong for the reason above.

### B2. The v99 answers were generated with a prompt layout another session considers wrong

`git -C /Users/brbrainerd/dev/vox diff` on `eval_spoke.rs` and `eval_harness_suites.rs` (uncommitted) [VERIFIED: diff read this session]:
- Rewrites the prompt layout for **all six harness suites** to match training: `tool` turns keep their own role (v99 eval wrapped them as user `<tool_response>`), earlier assistant turns get an empty think block; injection_resist keeps the user turn.
- Adds `inputs.prompt = "training-chatml"` to each report.
- Also changes vuv/rust/polyglot prompting and scoring (not harness).
- Does **not** touch `eval_gate/*`, so gating logic is unaffected.

Consequences: (1) the v99 verdicts are valid paired comparisons (base and adapter saw the same prompt) but describe behaviour under the old layout; the 27B `agent_episodes` drop may be partly a prompt artifact, and the postmortem and Phase 663 diagnosis must say so. (2) Once that diff lands, new reports cannot be paired with the old frozen baselines. The gate must refuse a pair whose `inputs.prompt`/`decode`/scorer id differ.

**Conflict avoidance:** Phase 662 needs no change to `eval_spoke.rs` or `eval_harness_suites.rs`. Do not touch them. The other session also edits `populi/dispatch.rs` (2 added lines near 760) and `populi/mens_tail_subcommands.rs` (4 lines near 66); add `GateStatus` as a separate variant and match arm away from `EvalSpoke`.

### B3. The earlier scorer commit is not recorded

Suite reports have no commit field. Checkpoint headers record only `scorer: "eval_spoke::<suite> v1"` plus adapter weight blake3 or base snapshot path. The commits in the old receipts (`07a7005b0` for 0.8B-9B, `2e9102b42` for 27B) are the **gate** binary. 27B adapter `agent_episodes` was scored 2026-12-05, its other five suites 2026-12-10. Receipts can honestly record: scorer ids, report file mtimes, the prior receipt's `source_commit`, and `outputs_commit: "unrecorded"`. Do not invent a scorer commit. This partially limits the locked decision "Receipts record that outputs came from the earlier scorer commit".

### B4. "Keep using, but warn" collides with existing hard refusals

- `assert_serve_preconditions` (`populi/dispatch.rs:1050`) bails unless root `gate_receipt.json` has `overall_passed: true`.
- `mens_run_gate_status` (`vox-orchestrator/src/catalog.rs:1168`) excludes a run from live routing when that receipt says false.
- `mens_serve.rs:385` (GUI) skips such a run in model auto-selection.

The root receipts of 0.8B-9B are **passed** (written with `--policy ...v99-<size>.yaml`) while their `gate_receipt.harness.json` are v98 **failed**; 27B's root receipt is failed. (This corrects research/ARCHITECTURE.md's "never re-gated under v99".) So: if the new gate wrote FAIL/INCONCLUSIVE into the root receipt, serve and catalog would stop using the adapter, contrary to the decision.

**Recommendation:** a relative-policy run writes only `gate_receipt.<spoke>.json` + `spoke_gates.json`; the root receipt and the ladder/collateral refusals stay as they are. For 27B, whose root receipt was written by a retired per-size spoke policy, treat such a root receipt (`policy` is a spoke policy, not the ladder) as warn-only in the three places above, or accept that 27B stays unservable as today. Planner should pick the former unless the user objects.

### B5. The "already-registered v98 4B candidate" is not registered by any production code

`register_harness_condense_candidate` (`mens_spoke_routing.rs:312`) is called only from a test (line 679). The registration is a claim in `contracts/reports/mens-v98-harness-spoke-summary.json:157-158`. The real path by which v98-harness-4b enters routing is `MensCatalog` discovery. So "warn, do not remove" = flag it in `MensCatalog`; "block new registration" = make `register_harness_condense_candidate` require a passed gate state. `register_calibrated_mens_adapter`'s only production caller (`vox-cli-research/src/model/eval.rs:303`) registers a synthetic in-memory entry; leave it.

## Architectural Responsibility Map

| Capability | Primary tier | Secondary | Rationale |
|---|---|---|---|
| Verdict math, power, tri-state, bound-input comparison | `vox-eval` (L2, pure) | none | Already holds the statistics and `gate_state` |
| Policy resolution, gate rows, warning text | `vox-populi::mens::gate_policy` | none | Single reader for CLI, hub publish, orchestrator |
| Receipt writing, linter, gate-status | `vox-ml-cli` | none | CLI owner of eval-gate |
| Adapter flag in catalog | `vox-orchestrator` | MCP `local_model_status` | Existing catalog |
| Badge | `vox-gui` Rust DTO + React | none | UI-SPEC |
| Baselines, receipts of record | `contracts/` (tracked) | none | `mens/runs/` is gitignored |

## Code map (all read this session)

| Area | Location | Notes |
|---|---|---|
| CLI gate entry | `crates/vox-ml-cli/src/commands/mens/eval_gate/run_gate.rs` | `TRAINED_SPOKE_POLICIES` L14-20 (`vox-lang`, `rust`, `harness`, `tool-selection`, `argument-generation`); `spoke_has_eval_artifacts` L22-34; `run_eval_gate` L75-387; receipts write `"suites": {}`, `"datasets": []` (L217-218, 288-289); extra v99 prefix heuristic L250-255; HF auto-sync L314-382 |
| Resolver | `crates/vox-populi/src/mens/gate_policy.rs` | `detect_run_size_slug` L58-94; `resolve_spoke_policy_rel` L99-141 (dir prefix `v99-`, `suite_report.vox_native.json`, `n >= 80`); `spoke_gate_rows` L149-276; `applying_rows` L282-300; tests L415-475 use the v99 yaml |
| Suite gating | `eval_gate/check_run.rs` L808-884 | Control = run-dir `suite_report.<suite>.base.json`. 887 lines: do not grow; add sibling `check_relative.rs` |
| Policy types | `eval_gate/policy.rs` L11-44 | `EvalGatePolicy`, `SuiteGate` are `deny_unknown_fields`; `SuiteGate` fields: `report_file, min_problem_count, min_pass_rate, min_group_pass_rate, max_mcnemar_p, block, require_report` |
| States | `crates/vox-eval/src/gate_state.rs` | L15-20 `Passed, Failed, NeedsReGate, NotRun` (serde snake_case); `CurrentGate { policy_blake3, adapter_sha256 }` L42-45; `gate_state` L97-172; `substantive_gate_count` L85-94 ignores messages containing "not applicable"/"skipped"/"missing" |
| Stats | `corpus_stats.rs` | `mcnemar_exact_p(b,c)` L46; `paired_compare` L60; `holm_reject(p, alpha)` L88; `wilson_interval` L143 |
| NI | `paired_ni.rs` | `paired_difference_ci(a,b,c,d,z)` L28; `ni_verdict(ci, margin)` L72 -> `NonInferior/Inconclusive/Inferior` |
| Power | `reasoning_slice.rs` | `mcnemar_one_sided_p(losses, gains)` L80; `mcnemar_power(n, p_loss, p_gain, alpha)` L112; brute-force oracle test L678-710 |
| Serve | `populi/dispatch.rs` L385-398, L1043-1086 | `assert_serve_preconditions` is `#[cfg(feature = "gpu")]` |
| Publish | `vox-populi/src/mens/hub_sync.rs` L270-370 | `verify_publish_gates` needs ladder row and every applying spoke row `Passed`; any new non-passed state is blocked automatically; `force_ungated` is an existing override |
| Routing checker | `vox-populi/src/mens/tensor/domain_router.rs` L1089-1128 | Reads stored `state == "passed"`; leave |
| Spoke adapter resolve | `vox-populi/src/mens/serving/spoke_route.rs` | No production callers |
| Catalog | `vox-orchestrator/src/catalog.rs` L1139-1287, `MensRunStatusEntry` L1152 (constructed ~L1652, ~L1743) | 2860 lines: add one field, put logic in vox-populi |
| GUI | `vox-gui/src/commands/mens_run_reports.rs` (`MensRunReportsDto` L171-178, `read_run_reports` L550); `ui/.../Models/MensTrainingView.tsx` `MensRunReportsPanel` L580-690; mock `ui/e2e/lib/tauriMock.ts:2098` | `INITIAL_LADDER` (L329) is reachable: it is the initial `useState` (L831). Full fix is Phase 663 |
| Auto-sync in GUI | `MensTrainingView.tsx` L601-612 | Triggers `mens hub upload` from the root receipt; CLI-side `verify_publish_gates` still blocks |
| Profiles | `mens/config/domain-profiles.yaml` | `harness.eval_gate: mens/config/eval-gates-harness-v98.yaml` (L140); `rust` -> `eval-gates-rust.yaml`; `vox-lang` -> `eval-gates.yaml`; `tool-selection`/`argument-generation` have none |
| Schemas | `contracts/mens/gate-receipt.v2.schema.json`; `spoke-gate-state.v1.schema.json` (rows `additionalProperties: false`, state enum of 4); `spoke_gates.v1.schema.json` (same 4-value enum) | Only the first two are loaded by tests (`run_gate.rs` L459, L495). The publisher writes `spoke_gates.json` from `spoke_gates_json()`; add `inconclusive` to **both** enums |
| Operator surfaces | `contracts/cli/command-registry.yaml` (~L9362), `contracts/operations/catalog.v1.yaml` (`mens.eval-gate` ~L25211) | A new `gate-status` command needs rows plus `command-sync` |

`--no-hf-sync` already exists on `eval-gate` (`mens_tail_subcommands.rs:25-27`).

## Crate edges and placement

[VERIFIED: contracts/ci/crate-edges.allow.v1.json parsed this session]
- Edges into `vox-eval` exist from: vox-cli, vox-cli-research, vox-compiler, vox-corpus, vox-ml-cli, three mens-candle plugins, vox-populi. **None** from vox-orchestrator, vox-orchestrator-mcp or vox-gui.
- Existing: vox-orchestrator -> vox-populi; vox-gui -> vox-orchestrator, vox-orchestrator-mcp (no vox-populi, no vox-eval).

[VERIFIED: crates/vox-orchestrator/Cargo.toml:51, vox-populi/Cargo.toml:79-80, vox-populi/src/mens/mod.rs:30-31]
- `runtime = ["vox-actor-runtime", "vox-populi/mens", "lsp"]` (default feature of vox-orchestrator).
- `gate_policy` is `#[cfg(feature = "mens-hf-hub")]`; `dep:vox-eval` is enabled only by `mens-train` and `mens-hf-hub`.

**Do:** add `"dep:vox-eval"` to vox-populi's `mens` feature; gate `gate_policy` on `mens`. Its only hub dependency is `hub_repo::size_policy_slug` inside `detect_run_size_slug`, which is deleted. Check `hex_encode`/`serde_yaml` availability under `mens` with `cargo check -p vox-populi --features mens`. Return a vox-populi-owned (or re-exported) flag type so vox-orchestrator never names `vox_eval`. This changes features, not the edge set. Do not enable `mens-hf-hub` from the orchestrator (drags hf-hub, reqwest, askama). `#[cfg(not(feature = "runtime"))]` in the catalog must report "unknown", never pass.

## Spike S3 (done on paper, no inference)

Source: `/Users/brbrainerd/dev/vox/mens/runs/v99-harness-v2-*` read-only. g = items only the adapter passes, l = only the base passes, p = two-sided exact McNemar, CI = Newcombe-10 95% for adapter minus base.

| Suite (n) | 0.8B | 2B | 4B | 9B | 27B |
|---|---|---|---|---|---|
| **harness_combined (200)** base->adapter | 22->88 | 83->116 | 116->134 | 125->147 | 157->147 |
| g/l, p | 73/7, 5.8e-15 | 53/20, 1.4e-4 | **31/13, 0.0096** | 34/12, 0.0016 | **20/30, 0.203** |
| **agent_episodes (72)** | 6->27; 24/3, 4.9e-5 | 36->36; 14/14, 1 | 54->56; 13/11, 0.84 | 61->63; 6/4, 0.75 | **65->47; 3/21, 2.8e-4** (CI -0.368..-0.126) |
| vox_native (36) | 14/0, 1.2e-4 | 14/2, 0.0042 | 5/1, 0.22 | 12/3, 0.035 | 5/2, 0.45 |
| skill_dispatch (24) | 20/0, 1.9e-6 | 3/1, 0.63 | 2/0, 0.5 | 2/1, 1 | 0/0, 1 |
| patch_edit (24) | 8/0, 0.0078 | 5/1, 0.22 | 0/0, 1 | 1/2, 1 | 0/2, 0.5 |
| injection_resist (24) | 4/4, 1 | 11/2, 0.022 | 5/1, 0.22 | 5/2, 0.45 | 7/4, 0.55 |
| condense (20) | 3/0, 0.25 | 6/0, 0.031 | 6/0, 0.031 | 8/0, 0.0078 | 5/1, 0.22 |
| **Verdict (design psi <= 0.349)** | **PASS** | **PASS** | **PASS** | **PASS** | **FAIL** |

All three cross-check figures confirmed: 4B 31/13 p=0.0096; 27B harness_combined 20/30 (p=0.203, not significant); 27B agent_episodes 65/72 -> 47/72. The 27B drop survives Holm over six side suites (2.8e-4 <= 0.05/6).

Two structural facts:
- `harness_combined` (200) is exactly the union of the other six (72+36+24+24+24+20), ids prefixed `<suite>::`. The gate should verify this, or a stale aggregate can be judged.
- Under the n >= 100 rule the harness spoke has **no guard suite**; all six side suites are diagnostic. The NI path is exercised by fixtures only.

## Standard Stack

No new dependencies. Use `vox-eval` (functions above), `vox-crypto` (`secure_hash` + `hex_encode` for every blake3, per crypto policy), `serde_yaml`, `serde_json`, `vox-jsonschema-util` (schema tests). The phase installs no external packages, so the Package Legitimacy Audit does not apply.

## Don't Hand-Roll

| Problem | Do not write | Use |
|---|---|---|
| Exact power | New enumeration | `mcnemar_power(n, p_loss, p_gain, alpha)` |
| McNemar / Holm / NI | New stats | `mcnemar_exact_p`, `holm_reject`, `paired_difference_ci` + `ni_verdict` |
| Canonical hashing | New serializer | `gate_state::canonical_json` + `vox_crypto` |
| Pairing | `suite_verdict` (silently skips unmatched ids) | New strict pairing: identical, unique id sets or INCONCLUSIVE |
| Size detection | Any name heuristic | base_pin lookup in the baseline index |

**Power call** (checked with a Python transliteration of `mcnemar_power`, which matches the oracle vectors below to 12 digits; the Rust function itself was not executed): `mcnemar_power` rejects one-sided on its "loss" argument. Two-sided p < 0.05 in the gain direction equals one tail < 0.025, so:

```rust
// power to see +effect with two-sided alpha, discordance psi (psi >= effect)
mcnemar_power(n, (psi + effect) / 2.0, (psi - effect) / 2.0, alpha / 2.0)
```

**Independent oracle vectors** (Python integer trinomial enumeration, effect 0.12, psi 0.25, alpha 0.05): n=30 -> 0.141389450074; n=40 -> 0.220567874086; n=72 -> 0.457078566208; n=200 -> 0.921733005307. Hardcode these; commit no script. For NI use the Spike S3 CI above as a vector (independently re-implemented in Python; same formula, so it checks the code, not the method).

## Architecture Patterns

```
adapter_card.json (base_pin)  domain-profiles.yaml (eval_gate)
          \                        /
        resolve (fail closed on missing pin / unknown pin)
                     |
  policy v2 + frozen-baselines index[base_pin] + run-dir suite reports
                     |
  pairing checks (ids, decode, prompt, scorer id, combined == union)
                     |
  relative_gate -> primary McNemar+power | guard NI | diagnostic Holm
                     |
  gate_receipt.harness.json {verdict, suites, bound inputs}
                     |
  spoke_gate_rows (recompute staleness) -> gate-status | publish block | catalog flag | GUI badge | serve warning
```

### Pattern 1: verdict precedence (pin in a table test)
1. Any bound input differs -> `needs_re_gate`.
2. Primary significantly worse (p < 0.05, l > g), OR any side suite with Holm-significant regression, OR any guard `Inferior` -> FAIL. FAIL outranks low power.
3. Missing report/base, pairing mismatch, design power < 0.80, primary not significantly better, or any guard `Inconclusive` -> INCONCLUSIVE.
4. Else PASS.

Holm family = all non-primary suites (m=6), two-sided p, rejection counted only when l > g. Group rates and zero-base suites (condense base 0 at four sizes) are reported, not gated.

Receipt: add `verdict` (`pass|fail|inconclusive`), keep `overall_passed = (verdict == pass)`. Add `GateState::Inconclusive`; `gate_state` reads `verdict` right after the hash checks. Keep rule messages free of "skipped"/"missing"/"not applicable" for evaluated suites. Adding the variant breaks exhaustive matches in `hub_card/facts.rs` and `index_facts.rs`.

### Pattern 2: one resolver
`domain-profiles.yaml[spoke].eval_gate` + base pin (`adapter_card.base_hf_id|base_model`, cross-checked with `training_manifest.base_model` if both present; disagreement is an error). Applicable spokes = card `spokes` claims. Delete `TRAINED_SPOKE_POLICIES`, `spoke_has_eval_artifacts`, `detect_run_size_slug`, `resolve_spoke_policy_rel`, the L250-255 prefix override, five `eval-gates-harness-v99-*.yaml`, and `eval-gates-harness-v98.yaml` (referenced only by code being changed and two history docs/reports). The `eval-gates-rust-v99-*.yaml` files are referenced by no code once the resolver is gone; delete them too (GATE-01 "per-size YAMLs").

Scope: only `harness` moves to the relative rule (select by a `rule: relative_v2` key). `rust` and `vox-lang` keep their legacy policies: `rust_bench` has n=80, which the pre-registered rules cannot certify. State this in the plan. **Superseded for rust** by CONTEXT "Decision after plan check": rust also uses `relative_v2` against its frozen base (it can FAIL, reads INCONCLUSIVE instead of PASS at n=80, and never falls back to the absolute floor); only `vox-lang` keeps a legacy policy.

### Pattern 3: tracked baselines and bound inputs
- `contracts/mens/frozen-baselines/<size>/suite_report.<suite>.json` (7 per size, about 320 KB total; no `ckpt.jsonl`, those hold raw model output).
- `contracts/mens/frozen-baselines.v1.json`: per `base_pin`: size label, dir, per-file blake3, per-suite item-file blake3 (`mens/data/harness_suites/*.v1.jsonl`, `agent_episodes/episodes.v1.jsonl` + `tool-catalog.v1.json`), decode `{max_tokens:1024, temperature:0.0, seed:42, prefix_cache:true}`, scorer ids, prompt tag (`legacy`).
- **Strip absolute paths** from the copied reports (`inputs.items` contains `/Users/<name>/...`; the repo is public). The control is always loaded from this index, so byte equality with the run-dir copy is not needed; compare `(id, passed)`.
- Receipt `inputs`: `suites{name: {report_blake3, base_blake3, items_blake3, n}}`, `datasets`, `base_pin`, `adapter_sha256`, `decode_blake3` (currently null for harness: it is read only from the collateral report), `scorer`. Staleness compares these key by key so the badge tooltip can name what changed.
- "Current scorer" must come from the index, **never** from the running binary's `VOX_GIT_HASH`, or every commit invalidates every receipt. Keep `source_commit` as information only.
- At gate time verify `adapter_sha256` against the weights when present; `gate-status` trusts the card (no rehash of 40-435 MB weights).
- `CurrentGate` gets an optional field so existing constructors stay simple.

### Pattern 4: linter
Pure function over (policy, baseline index, receipts), run as a Rust test over committed files (no new CI job). Reject: any `min_pass_rate` equal to 0.0 or below any frozen base rate; `max_mcnemar_p >= 1`; in `relative_v2`, any absolute floor in the verdict path (usability numbers go in a separate `report_only` key); missing primary or more than one; receipt whose `policy_commit_unix > timestamp_unix`.

### Pattern 5: flags
`gate-status [--runs-dir] [--write] [--json]`: one row per (spoke with `eval_gate`) x (base pin in index), state, reason, and the exact re-gate command. Pure file IO. One shared `warning_for(run_dir) -> Option<String>` in `gate_policy` feeds serve (`eprintln!`), `MensRunStatusEntry`, and the GUI DTO, with `unknown` when unreadable (UI-SPEC). Put the badge in a new `GateBadge.tsx`; `MensTrainingView.tsx` gains only import + one element.

### Pattern 6: the re-gate batch
1. Policy + baselines committed first (clean tree), binary built through the broker from that commit.
2. Stage copies of the run-dir JSON/JSONL (`adapter_card`, `training_manifest`, `telemetry.jsonl`, `suite_report.*`) into the worktree's gitignored `mens/runs/`; symlink weights read-only. Never write into `/Users/brbrainerd/dev/vox`.
3. `eval-gate --run-dir R --no-hf-sync` for the five sizes in one invocation sequence.
4. Copy receipts (relative `run_dir`) to `contracts/reports/mens/v99-regate/` with a batch manifest.
5. Generate the postmortem table from those receipts (a `gate-status` markdown output is enough) into `docs/src/architecture/mens-v99-harness-regate-findings-2026.md` (frontmatter + `kb:summary` required).

Postmortem caveats to include: B2, B3; four runs `capped: true` (all but 2B), 27B 44 optimizer steps; the training file `target/dogfood_v99/harness_train_v2/train.jsonl` **no longer exists**, so training-data leakage cannot be re-verified (the original receipts scanned 21 files).

## Common Pitfalls

1. **Observed-power circularity** (B1). Warning sign: an overwhelmingly significant adapter reads INCONCLUSIVE.
2. **Root receipt overwrite** (B4). Warning sign: serve refuses after a re-gate. Also running `eval-gate` without `--policy` still writes a ladder receipt to the root file, which fails for harness-only runs: for the batch, the relative path must not rewrite the root receipt.
3. **git-log-time linting breaks** on shallow CI checkouts and after squash merges (policy appears committed at merge time). Instead: at gate time refuse a dirty or untracked policy file, record `policy_commit` and `policy_commit_unix` in the receipt, and lint those recorded values.
4. **Changing `policy_hash_input`** (`gate_state.rs` L72-82) would invalidate every ladder receipt and hub fixtures. Put the rule version inside the policy file.
5. **Feature-gated tests that never run.** `vox-populi` default features are empty: `cargo nextest run -p vox-populi` skips `gate_policy`. `assert_serve_preconditions` tests are `gpu`-only. Put warning logic in vox-populi and test with features.
6. **vox-ml-cli's own `mens-hf-hub` cfg** guards `spoke_gates.json` writing (`run_gate.rs` L300) and is not in `mens-base`. `gate-status --write` must not depend on it.
7. **Existing tests that will fail by design:** `multi_spoke_eval_gate_writes_per_spoke_receipts...` (expects `tool-selection`/`argument-generation` receipts), the two v99 tests in `gate_policy.rs`.
8. **Eval prompt change landing mid-phase** (B2): pairing check on `inputs.prompt` is the guard.
9. **Fail-closed leakage precondition:** `check_run` always runs it. The relative path must keep it (record file count).
10. **Stale installed binary:** gate with a fresh build (STATE.md blocker).

## Runtime State Inventory

| Category | Found | Action |
|---|---|---|
| Stored data | Receipts and `spoke_gates.json` in `/Users/brbrainerd/dev/vox/mens/runs/*` naming deleted policies | They become `needs_re_gate` automatically; no migration. Re-running eval-gate there is the operator's step after merge |
| Live service config | HF Hub cards may carry old spoke states | None this phase (HF sync off) |
| OS-registered state | None found (no scheduled task references policy names; not exhaustively audited) | None |
| Secrets/env vars | `VOX_MENS_HF_SYNC` (unchanged) | None |
| Build artifacts | Installed `vox` / `vox-ml-cli` predate the checkout | Rebuild before the batch |

## Suggested plan split

| Plan | Wave | Depends | Content | Owns |
|---|---|---|---|---|
| 01 Gate core | 1 | user answer on B1 only for the constant | `relative_gate.rs`, `GateState::Inconclusive`, bound-input staleness, oracle vectors, null control (GATE-02/03/07) | `vox-eval/**`, both spoke-gate schemas, `gate-receipt.v2.schema.json`, `vox-populi/src/mens/hub_card/{facts,index_facts}.rs` |
| 02 Frozen baselines | 1 | none | Tracked reports + index + integrity test (GATE-05 data) | `contracts/mens/frozen-baselines*`, `contracts/index.yaml` |
| 03 Policy + linter | 2 | 01, 02, **B1 approved** | `eval-gates-harness.v2.yaml`, policy fields, `policy_lint.rs` (GATE-04). This commit precedes every receipt | `mens/config/eval-gates-harness.v2.yaml`, `eval_gate/{policy.rs,policy_lint.rs}` |
| 04 Resolver + eval-gate wiring | 3 | 01-03 | Delete heuristics and YAMLs, `check_relative.rs`, bound receipts, `warning_for` (GATE-01/05) | `vox-populi/src/mens/{gate_policy.rs,mod.rs}`, `vox-populi/Cargo.toml`, `eval_gate/{run_gate.rs,check_relative.rs,mod.rs,tests.rs}`, `domain-profiles.yaml`, deleted YAMLs |
| 05 gate-status + serve warning | 4 | 04 | CLI command, registry rows, serve warn / B4 (GATE-06) | `mens/gate_status.rs`, `populi/{dispatch.rs,mens_tail_subcommands.rs}`, command registry, operations catalog, generated CLI docs |
| 06 Catalog flag + registration block | 4 | 04 | (GATE-06) | `vox-orchestrator/src/catalog.rs`, `models/registry/mens_spoke_routing.rs` |
| 07 Axis badge | 5 | 06 | UI-SPEC + Playwright (GATE-06) | `vox-gui/src/commands/{mens_run_reports.rs,mens_serve.rs}`, `GateBadge.tsx`, `MensTrainingView.tsx` (2 lines), `tauriMock.ts`, new e2e spec |
| 08 Re-gate batch + postmortem | 5 | 05 | GATE-08 | `contracts/reports/mens/v99-regate/**`, findings doc |

`hub_sync.rs` needs no change unless a test fixture breaks (owner then: plan 04).

## Validation Architecture

Framework: `cargo nextest` 0.9.143 (present), Vitest and Playwright for UI. Hosted CI is the gate; local runs are targeted only. Changes under `contracts/` make PR CI run the full workspace suite. Run cargo in the background through the build broker.

| Req | Behaviour to prove | Command | Exists? |
|---|---|---|---|
| GATE-01 | Missing/unknown pin fails closed naming it; run dir name irrelevant; mutation: break resolver, test fails | `cargo nextest run -p vox-populi --features mens-hf-hub gate_policy` | tests to write (plan 04) |
| GATE-02 | Role tests; 27B-shaped fixture FAILs; unmatched ids INCONCLUSIVE | `cargo nextest run -p vox-eval relative_gate` | Wave 0 |
| GATE-03 | Power oracle vectors; low n INCONCLUSIVE even when significant; precedence table | `cargo nextest run -p vox-eval relative_gate` | Wave 0 |
| GATE-04 | Four bad fixtures rejected; committed v2 policy passes | `cargo nextest run -p vox-ml-cli policy_lint` | Wave 0 |
| GATE-05 | Index hashes match files; flipping each bound input gives `needs_re_gate` | `cargo nextest run -p vox-eval gate_state` and `-p vox-ml-cli eval_gate` | partly |
| GATE-06 | gate-status with no GPU; publish refuses inconclusive; catalog entry flagged but still listed; condense registration refused unless passed | `cargo nextest run -p vox-ml-cli gate_status`; `-p vox-populi --features mens-hf-hub hub_sync`; `-p vox-orchestrator mens` | partly |
| GATE-06 (UI) | Four badge states incl. `unknown` | `cargo nextest run -p vox-gui mens_run_reports` (needs `vox run scripts/gui-build.vox` once per worktree); `pnpm --dir crates/vox-gui/ui typecheck`; `pnpm --dir crates/vox-gui/ui exec playwright test e2e/mens-gate-badge.spec.ts` | Wave 0 |
| GATE-07 | Each tracked baseline vs itself: g=0, l=0, p=1, INCONCLUSIVE, never FAIL | `cargo nextest run -p vox-ml-cli check_relative` | Wave 0 |
| GATE-08 | Tracked receipts reproduce Spike S3 counts and verdicts from tracked baselines; lint passes over them | `cargo nextest run -p vox-ml-cli v99_regate` | Wave 0 |

GATE-08 test caveat: adapter reports are gitignored, so CI can verify receipts against the tracked baselines and recorded counts, not recompute adapter items. Consider tracking the five sets of adapter reports too (about 320 KB, paths stripped) so the postmortem is reproducible anywhere; recommended.

Sampling: per task, the one command above; per wave, `cargo check -p <touched crate>`; phase gate is green hosted CI on a draft PR (keep under 100 files for CodeRabbit).

## Security Domain

| ASVS | Applies | Control |
|---|---|---|
| V2/V3 Auth, sessions | no | |
| V4 Access control | yes (publish/registration block) | `verify_publish_gates`; `force_ungated` remains an explicit operator override |
| V5 Input validation | yes | `deny_unknown_fields` policy structs, schema validation, capped reads (`read_utf8_path_capped`); unreadable gate data is `unknown`, never pass |
| V6 Cryptography | yes (integrity hashes) | `vox-crypto` only |

Threats: edited or hand-written receipt (tampering): recompute states from bound hashes; hand-edited baseline: index blake3 test; absolute paths/usernames leaking into the public repo: strip before commit.

## Project Constraints (from CLAUDE.md / AGENTS.md)

- Tests first: every new `pub fn` has a test in the same file; verify guards by mutation.
- No new crate edges; `exceptions` entries and baseline regeneration are user-only.
- Do not grow `check_run.rs`, `eval_spoke.rs`, `MensTrainingView.tsx`.
- Automation only as `.vox`; no `.py`/`.sh`.
- Hash and sign through `vox-crypto`.
- Never `cargo fmt --all` (use `vox run scripts/fmt.vox`); local runs are per-crate only; background long commands.
- Do not hand-edit generated files; docs need frontmatter, `topic`/`domain`, `authorship`, `kb:summary`.
- GUI change requires a Playwright stepper with screenshots (not committed).
- Branch work, draft PR, no push to main.

## Environment Availability

| Dependency | Available | Note |
|---|---|---|
| cargo (broker shim), cargo-nextest 0.9.143 | yes | |
| v99 run dirs | yes | only in `/Users/brbrainerd/dev/vox/mens/runs`, read-only |
| GPU | not needed | |
| v99 training JSONL | **no** | leakage re-scan impossible |

## Assumptions Log

| # | Claim | Risk if wrong |
|---|---|---|
| A1 | [ASSUMED] "Plugin catalog" in CONTEXT/GATE-06 means the model-adapter catalog (`MensCatalog`); `vox-plugin-catalog` lists plugins, not adapters (grep of `catalog.toml` and `src/` showed no adapter listing) | Flag lands in the wrong place |
| A2 | [ASSUMED] `design_discordance: 0.30` is an acceptable pre-registered value | Verdicts or policy need a new version (see B1) |
| A3 | [ASSUMED] PRs merge by squash/queue, so git commit times are unreliable | Pitfall 3 design is merely extra safe |
| A4 | [ASSUMED] `gate_policy` compiles under `mens` once the hub_repo call is removed (not compiled this session) | Small feature fix in plan 04 |

## Open Questions (RESOLVED)

1. **B1 power discordance** (user): RESOLVED. The user fixed design_discordance at 0.30 (CONTEXT "Decision after plan check"). The same decision makes rust relative too: rust is gated against its frozen base with the same rules, so at n=80 it can FAIL but never PASS; this supersedes the Pattern 2 line that kept rust on its legacy policy.
2. **B4 27B serving**: RESOLVED. Warn-only, narrowed: a failed root receipt is downgraded only when its policy is on an explicit list of retired harness policy paths and every failing blocking row is a `suite.*` row (plan 04 `retired_root_receipt`).
3. **Track adapter reports** for reproducibility: RESOLVED. Yes; the five adapters' per-item reports are tracked under `contracts/reports/mens/v99-regate/` (plan 02).

## Sources

Primary (HIGH): source files and v99 artifacts cited above, read this session; Spike S3 and power numbers computed from item files with throwaway Python outside the repo. No web research: the phase is entirely in-repo. Milestone research (`research/SUMMARY.md`, `ARCHITECTURE.md`, `PITFALLS.md`, `STACK.md`) was reused and corrected where noted.

**Valid until:** the eval-prompt diff (B2) lands or `eval_gate/` changes; re-check then.
