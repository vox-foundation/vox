# Requirements: Vox — `v11.8` (`mens-hub-spoke-pipeline-v118`)

**Defined:** 2026-12-16
**Core Value:** Every MENS hub and spoke operates under strict control/data-plane separation, 4-tier least-expressive-power execution triage, 4-layer semantic decontamination, `0.8B`-first canary gating (`G0..G5`) with honest tri-state relative verdicts, and precision-matched 6-hub serving before expensive multi-epoch `>= 2B` training runs start.

## v1 Requirements

### SSOT Collapse & Precision Contract (`SSOT`)
- [x] **SSOT-01**: Unify `contracts/mens/spoke-scope-policy.v1.yaml` (`x-vox-version: 2`), `mens/config/domain-profiles.yaml`, `contracts/mens/training-presets.v1.yaml`, and `mens/config/gpu-specs.yaml` onto the `Qwen3.5/3.8` (`0.8B`–`27B`) ladder and `seq_len: 4096` for active code spokes (`oratio` keeps `2048`: it trains on short spoken utterances at `0.8B`) while preserving `DEFAULT_MODEL_ID` contract tests.
- [x] **SSOT-02**: Keep `mens/config/hub-cards.yaml` strictly digit-free in prose (`has_stray_digit`) and golden-aligned (`SpokeStatus::Planned` absent) with `vox ci spoke-policy-guard` passing with zero violations.
- [x] **SSOT-03**: Enforce standard LoRA scaling ($\alpha/r = 2.0$ for $r \in \{16, 32\}$, `rslora` reserved for $r \ge 64$) and `effective_lora_lr = lr * (lora_scale / 2.0)` + `effective_batch_seqs <= 16` auditing in training preflight.
- [x] **SSOT-04**: Extend `ExternalServingHandoffV1` with `min_engine_versions`, `training_base_precision`, `serving_precision_rule`, and `banned_quant_tiers`.
- [x] **SSOT-05**: Reject unmerged NF4-trained adapters on BF16 serving bases, `mxfp4` MLX fusion, `Q3_*`/`Q2_*` GGUF tiers, and vulnerable engine versions (`vLLM < 0.35.0`, `mlx-lm == 0.31.0`) via deterministic validator functions.
- [x] **SSOT-06**: Publish and lint-verify the `v11.8` Architecture SSOT (`docs/src/architecture/mens-hub-spoke-pipeline-v118-ssot-2026.md`) and Wave Plan (`docs/superpowers/plans/2026-12-16-mens-hub-spoke-pipeline-v118.md`).

### Honest Relative Gate & 3-Attempt Ledger (`GATE`)
- [x] **GATE-10**: Implement `crates/vox-eval/src/relative_gate.rs` with `SuiteRole` (`PrimaryMcNemar`, `GuardNonInferiority`, `DiagnosticHolm`), `TriStateVerdict` (`Pass`, `Fail`, `Inconclusive`), and exact binomial McNemar statistical power calculation.
- [x] **GATE-11**: Enforce `Inconclusive` (never `Pass`) when an under-powered primary suite fails to reject null, and verify a base-vs-base null control test never fires.
- [x] **GATE-12**: Implement `lint_gate_policy` rejecting `0.0` usability floors, floors `< base_rate`, `max_mcnemar_p >= 1.0`, and missing base SHA pins.
- [x] **GATE-13**: Implement `crates/vox-eval/src/attempt_ledger.rs` with `DiagnosisClass` (`GateBookkeeping`, `DataContaminationOrCoverage`, `HyperparametersOrScale`, `CapacityLimit`) and `max_completed_attempts = 3`.
- [x] **GATE-14**: Enforce decision `D-1` so `ReGateOnly` and `IncompleteCapped` runs record receipts without consuming any of a cell's 3 attempts.
- [x] **GATE-15**: Require each subsequent attempt's `manifest_diff_axes` to mutate the previous failure's `DiagnosisClass`, and hard-block attempts after `CapacityLimit` or attempt `#4`.

### 4-Layer Decontamination & Clean Corpus Rebuild (`CORP`)
- [x] **CORP-01**: Upgrade `HeldoutFirewall` (`crates/vox-corpus/src/corpus/v7/decontaminate.rs`) with Type-2 AST clone hashing and `Qwen3-Embedding-0.6B` dense top-100 cosine screening ($\tau \ge 0.80$) + borderline judge quarantine before train/val/test splitting.
- [x] **CORP-02**: Complete a machine-readable audit (`CORPUS-AUDIT.json`) of all existing `mens/data/**` sources identifying React/JSX leaks, `/recipes` route collisions, primitive gaps, and under-powered suites.
- [x] **CORP-03**: Replace `mens/data/train/v11_vox_lang/RECIPE.md` shell concatenation with deterministic Rust `vox-ml-cli mens corpus build-spoke-dataset` running 100% `vox check` + all 5 VUV v2 static passes.
- [x] **CORP-04**: Purge or `vox import-ui` lift every `import react.*`, `use_state`, `className=`, `raw_class=`, and `onClick=` row from `spoke:vox-lang` training sets and enforce a minimum floor across all 30 VUV v2 primitives (`scroll_region >= 15`).
- [x] **CORP-05**: Enforce `70%` core / `20%` edge + leak-free `--compiler-repair` / `10%` OOS refusal mix (`--max-anchor-ratio 0.35`, permissive licenses only) and add Hammer 2.1 + CIPR function/parameter randomization to `harness` data.
- [x] **CORP-06**: Expand primary held-out suites (`vuv_v2_heldout`, `harness_v98`, `vox_arch_rust_bench`) to `n >= 105` (`>= 80%` power at `+12 pp`) with a sealed confirmation split and HumanEval-Vox cross-language control fixtures.

### 4-Tier Execution Triage & Tool Airlock (`TRIAGE`)
- [x] **TRIAGE-01**: Implement `<25 ms` Tier-0 RTK-style CLI stdout pruning inside `lifecycle_hooks.rs` (`PostToolBatch`) stripping passing-test noise by 60%–90% while preserving raw logs under `.vox/cache/tee/`.
- [x] **TRIAGE-02**: Populate structured `correction_hint` payloads across all `31/31` HIR validation sites in `crates/vox-compiler/src/hir/validate.rs (surfaced via typeck/diagnostics.rs)`.
- [x] **TRIAGE-03**: Implement calibrated (`ECE < 0.06`) Tier-1 encoder routing (`Qwen3-Embedding-0.6B` / `GLiNER2.5-Decide`) filling `SelectionIntent` and rejecting out-of-scope queries (`97%+`) with zero GPU KV-slot contention.
- [x] **TRIAGE-04**: Upgrade `select_tools_for_turn_ranked` to preserve KV prefix caches via immutable spoke-pinned core tools (`<= 6`) + append-only session-monotonic semantic shortlisting (`<= 4` overflow tools).
- [x] **TRIAGE-05**: Implement `SchemaShield-Lite` pre-call validation and 1-shot constrained repair ahead of `crates/vox-orchestrator-mcp/src/dispatch.rs`.
- [x] **TRIAGE-06**: Wire Tier-2 edge hooks for `LFM3-1.7B` (`Q4_0` 128K log triage on `8–16 GB` hosts) and macOS `SystemLanguageModel` prose-formatting offload.

### Control-Plane Star Topology & Containment Security (`CTRL`)
- [x] **CTRL-01**: Tighten `subagent_dispatch.rs` `max_chain_depth` from `5` to `1` (`chain_depth >= 1 -> Reject`), cap concurrent fan-out at `<= 7` workers, and force single-file `.vox` edits to `DispatchDecision::Inline`.
- [x] **CTRL-02**: Enforce Kernel Mode / User Mode tool stripping: remove `Edit`/`Write` from lead hub during fan-out, remove `Task` from `<150`-line leaf workers, and return typed JSON receipts instead of raw chat transcripts.
- [x] **CTRL-03**: Enforce Meta Rule-of-2 capability intersection in `crates/vox-orchestrator-mcp/src/profiles.rs` so no session holds untrusted input + private workspace/Clavis + external egress/mutation simultaneously.
- [x] **CTRL-04**: Pin `BLAKE3` digests of external MCP `tools/list` schemas and fail closed on unreviewed tool-metadata drift or rug pulls.
- [x] **CTRL-05**: Implement `--offline` loopback-only socket enforcement (proxies/redirects disabled) and `GET /v1/privacy/ledger` inside `vox-populi` transport.
- [x] **CTRL-06**: Add `InjecAgent` / WASP red-team prompt-injection and adapter-exfiltration regression tests to CI (`contracts/kb/redteam/`).

### Grammar Export & Constrained Decoding (`GRAM`)
- [x] **GRAM-01**: Replace the 33-line expression stub in `crates/vox-grammar-export/src/gbnf.rs` with full-module/script `Grammar` IR lowering (`@table`, VUV views, `RunMode::Script`).
- [x] **GRAM-02**: Wire `llguidance` Lark/CFG and `XGrammar-2` exports in `crates/vox-grammar-export/` and `vox-constrained-gen`, falling back safely around recursive/minItems XGrammar bugs.
- [x] **GRAM-03**: Ensure constrained decoding streams `<think>...</think>` unconstrained and activates `strict: true` grammar masks only after `</think>` or code-fence open.
- [x] **GRAM-04**: Canonicalize all generated JSON schemas in `json_schema.rs` to place union discriminators (`type`) and `reasoning` at position `0` with `": "` BPE token spacing.
- [x] **GRAM-05**: Enforce CVE-safe grammar builds (`llama.cpp > 55abc39` / `vLLM >= 0.35.0`) and disable CPU-side grammar masking on discrete-GPU Ollama fallbacks.

### Six-Hub Hardening, Safe Quantization & Live Promotion (`HUBS`)
- [x] **HUBS-01**: Enforce 2-step `16-bit dequantize + fuse -> Q8_0 / Q4_K_M / MLX-4bit affine` (`q_group_size=64`) export in `vox-quantize` and `vox mens export-mlx`, keeping norms `KeepF32` and `DownProj`/`VProj`/`Embedding`/`Output` at `Q6K`.
- [x] **HUBS-02**: Hard-block `Q3_*`, `Q2_*`, `mxfp4`, and unmerged NF4-on-BF16 exports across `vox-quantize`, `external_serving_handoff.rs`, and `hub_sync.rs`.
- [x] **HUBS-03**: Pin and verify serving manifests/containers to `vLLM >= 0.35.0` (`--max-loras 4 --max-lora-rank 32`), `SGLang >= 1.0.0`, `mlx >= 0.32.5` + `mlx-lm >= 0.32.2` (blocking `0.31.0`), and `llama.cpp > 55abc39`.
- [x] **HUBS-04**: Require `eval-gate` to verify the actual quantized artifact inside the target serving HTTP endpoint (`oMLX`, `vLLM`, `llama.cpp`, `Candle`) prior to `PublishAndRefresh`.
- [x] **HUBS-05**: Add OOS refusal-preservation parity checks (`FP16` vs. quantized artifact) and CSA-style LoRA backdoor trigger red-team probes (`2027` / exfiltration triggers) to promotion gating.
- [x] **HUBS-06**: Separate training run_summary peak VRAM from measured serving inference VRAM on Hub cards (`hub_card` / `vox-mens-index`) and enforce immutable `--revision` SHAs on `vox mens hub pull`.
- [x] **HUBS-07**: Demote Ollama (`:11434`) to zero-config single-model fallback only and validate `oMLX` 1-Metal-GPU mutual exclusion + `vm_stat` budget on Apple Silicon.

### Automated `.vox` Canary Runner, Ladder Escalation & aLoRA (`CANARY`)
- [x] **CANARY-01**: Author `scripts/mens-canary-pipeline.vox` (`vox run`) orchestrating `G1 -> G2 -> G4` (2-min `32`-step `Qwen3.5-0.8B` micro-overfit sanity probe) -> `G5` (`0.8B` `500 -> 1,500 -> 5,000` curve) with `sequential_mcnemar` Epoch-1 stop.
- [x] **CANARY-02**: Execute the recorded `v9.9` batch re-gate under `relative_gate` (`--no-hf-sync`) and emit the receipt-backed postmortem (`0.8B`, `2B`, `4B`, `9B`, `27B`).
- [ ] **CANARY-03** (pipeline/calibration gates implemented & verified in `canary_ladder.rs` + `mens-canary-pipeline.vox`; multi-hour GPU run deferred to operator): Run the `0.8B` `G4`+`G5` canary for `spoke:vox-lang` and `oratio` (3 seeds for variance calibration) and confirm $p < 0.05$, $b_{\text{only}} \le 3$, and `0` skipped `SyntaxSpan` alignments before touching `>= 2B` weights.
- [ ] **CANARY-04** (4B SFT+KL floor recipe validator & runner wired; multi-hour GPU run deferred to operator): Run the `4B` floor canary for `vox-arch` and `harness` using `v11.5` SFT+KL (`--kl-beta 0.05`, `--diff-focus-weight 2.5`, `--max-anchor-ratio 0.35`, standard $\alpha/r=2.0$) under the 3-attempt ledger.
- [ ] **CANARY-05** (ladder escalation state machine + sealed confirm gate implemented & verified; multi-hour GPU escalation runs deferred to operator): Promote only gate-passed canary recipes up `2B -> 4B -> 9B -> 27B` with sealed confirmation-split verification (retaining base routing for any spoke that fails to beat base significantly).
- [x] **CANARY-06** (post-SFT RLVR/DAPO residual-leakage trigger gate implemented & verified): Apply short post-SFT RLVR/DAPO cleanup on fresh prompts strictly if an SFT-passing spoke exhibits residual format or tool-hallucination leakage (`> 0%`).
- [x] **CANARY-07** (`vLLM >= 0.35.0` late-prompted `aLoRA` KV-sharing prototype & invariant validator implemented & verified): Prototype late-prompted Activated LoRA (aLoRA, $r=32$, `all-linear`, $t_{\text{invoke}}$ block-hash masking) on `vLLM v0.35.0` once `>= 2` promoted spokes co-reside in multi-turn trajectories.

## Resolved Research Items

Every recommendation in the 2026-12-16 research that v11.8 does not build is listed here with its final disposition (done, operator-only, or rejected) and the reason. Nothing is deferred.

| Research item | Decision | Reason / trigger to revisit |
|---|---|---|
| Phase 0: extend `parse_top_level_item` for `RunMode::Script` | Rejected (already shipped) | `Parser::parse_module_script` already accepts top-level statements (`crates/vox-compiler/src/parser/descent/mod.rs`, `vox run`). `GRAM-01` covers the grammar side. |
| Phase 0: `crates/_frozen.md` 103 -> 10 crate consolidation | Rejected | Tombstoned by the 2026-05-08 crate-organisation follow-up; crate layering is enforced by `layers.toml`. Out of scope for a MENS milestone. |
| `VOX_EXAMPLES_STRICT_PARSE` default in CI | Done outside a REQ | Now set on PR test shards in `.github/workflows/ci.yml` (was nightly-only). |
| `@llm` decorators emit runtime dispatch | Rejected (out of scope) | Compiler/runtime work, not MENS; belongs to the runtime milestone. |
| SWE-bench-Vox repo-level benchmark | Rejected (out of scope) | Needs `CORP-06` HumanEval-Vox baselines first; a separate eval milestone, not a v11.8 requirement. |
| MCP-Bench / tau-bench harness suites | Rejected for v11.8 | `harness_v98` sandboxed execution stays the primary gate; BFCL is diagnostic-only. Reopen as `GuardNonInferiority` suites if the harness spoke retrains. |
| Multi-LoRA throughput re-benchmark (vLLM 0.35, SGLang Triton vs csgmv) | Operator-only | Runs with the first live multi-spoke vLLM/SGLang deployment, on Vox's own prompt distribution. |
| Candle-server logit masking for grammar-constrained decoding | Rejected | Candle lacks XGrammar-2 and PagedAttention continuous batching, and its server does not mask logits against a grammar; constrained decoding is handed to vLLM at launch (`vox mens serve --engine vllm --grammar vox`). Revisit only if Candle gains an in-engine grammar backend. |
| Deterministic `.vox` HIR signature view for context reads | Rejected for v11.8 | The rule (never neural-compress code) is in the SSOT §2.1; the signature-only view is a context-engineering feature outside this milestone. |
| LLMLingua-2 prose compression | Rejected | Not needed. If ever added: XML-fenced prose only, deterministic per session (SSOT §2.1). |
| QDoRA for 4-bit reasoning variance | Rejected | Reopen only if the `CANARY-03` 3-seed calibration shows QLoRA spread `> 7.7 pp`. |
| OSFT (orthogonal subspace fine-tuning) | Not applicable | Spokes ship as runtime adapters; revisit if spokes are ever consolidated into dense weights. |
| Calibrated (imatrix / Unsloth Dynamic) GGUF quantization | Done (code) / operator-only (data) | `vox quantize --imatrix <file>` loads a llama.cpp `.imatrix` via `Imatrix::load_llama_file` and quantizes through `quantize_calibrated` (`quantize_checked`, tested). Producing the `.imatrix` (`llama-imatrix` on calibration text) is an operator step. Unsloth Dynamic per-layer bit allocation is rejected: `HUBS-01` pins the tier mixture. |
| CaMeL control/data-flow separation | Rejected for v11.8 | Rule-of-2 session scoping (`CTRL-03`) is the v11.8 boundary; CaMeL-style quarantined readers belong with untrusted-web tools. |
| Persisted `feedback-loop-state.json` circuit breakers | Rejected | In-session repair caps exist (agent loop, `SPEECH_CODE_MAX_REPAIR_ATTEMPTS`); cross-session persistence is not required. |

## v11.8 final coverage

Honest status per requirement (2026-12-17). "Software complete" means code is wired into a production call path with a test through that path; "operator-only" means the remaining step needs a GPU, model weights, or a live engine, and the code path plus dry-run/mock test ships.

| Requirement | Status | Evidence / remaining |
|---|---|---|
| SSOT-01..06, GATE-10..15 | Software complete | Validators and relative gate in `vox-eval`; the superseded `corpus_stats::evaluate_gate` (no callers) was deleted. |
| CORP-01 | Software complete; dense model operator-only | Layer 3 uses the dense `HttpEmbedder` when `--embedder-url` is set (hashed proxy otherwise, with a loud warning). Layer 4 uses `LlmJudgeAdjudicator` when `--judge-url` is set (any failure or non-`DISTINCT` verdict quarantines); otherwise every borderline row is quarantined. Operator: serve `Qwen3-Embedding-0.6B` and an OpenAI-compatible judge model. Mock test: `llm_judge_adjudicator_maps_verdicts_and_fails_closed`. |
| CORP-02..06 | Software complete | `build-spoke-dataset` pipeline; `.voxignore` is enforced in cross-repo text queries (gitignore-style `dir/`, name and glob patterns; test `text_query_skips_files_matched_by_voxignore`). |
| TRIAGE-01..06, CTRL-01..06, GRAM-01..05 | Software complete | See phase 672-674 verification files. |
| HUBS-01..05, HUBS-07 | Software complete | `vox quantize --imatrix` added (calibrated quantization). Live-endpoint checks need a running engine (operator). |
| HUBS-06 | Software complete; measurement needs Apple Silicon and a running engine | `vox mens serve --engine ... --model <run dir>` samples GPU telemetry around engine start and writes `serving_vram_mib` into `run_summary.json` via `serve_and_record_vram` (test: `serve_records_measured_vram_once_engine_is_listening`). Hosts without a telemetry probe record nothing, so the hub card shows "unmeasured" rather than a guess. |
| CANARY-01, 02, 06 | Software complete | Pipeline, re-gate postmortem, RLVR trigger gate. |
| CANARY-03..05 | Operator-only | Gates and runners implemented; multi-hour GPU canary and escalation runs need operator hardware. |
| CANARY-07 | Software complete; live vLLM check operator-only | `vox mens serve --engine vllm --alora-config <json>` sets `ServingHubPolicy.alora` (validated before launch); `vox mens alora-dispatch` drives `dispatch_alora_spokes` against a running vLLM (loopback test `alora_dispatch_action_posts_one_request_per_spoke`). Operator: confirm prefix-cache hits in vLLM `/metrics` with two promoted aLoRA adapters. |

## Traceability

| Requirement | Phase | Status |
|---|---|---|
| SSOT-01..06, GATE-10..15, CORP-02 | Phase 670 | Complete |
| CORP-01, CORP-03..06 | Phase 671 | Complete |
| TRIAGE-01..06 | Phase 672 | Complete |
| CTRL-01..06 | Phase 673 | Complete |
| GRAM-01..05 | Phase 674 | Complete |
| HUBS-01..07 | Phase 675 | Complete |
| CANARY-01..02 | Phase 676 | Complete |
| CANARY-03..04 | Phase 676 | Software complete; GPU run pending (operator) |
| CANARY-05 | Phase 677 | Software complete; GPU escalation pending (operator) |
| CANARY-06..07 | Phase 677 | Complete |

**Coverage:** 48/48 requirements mapped across Phases 670–677; 0 orphans, 0 duplicates.
