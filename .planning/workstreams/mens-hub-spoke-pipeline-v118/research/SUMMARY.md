# Project Research Summary

**Project:** Vox — Milestone `v11.8` (`mens-hub-spoke-pipeline-v118`: Decoupled Hub-and-Spoke Architecture, 4-Tier Triage, Zero-Regret Post-Training & 6-Hub Serving Hardening)
**Workstream:** `mens-hub-spoke-pipeline-v118` (`Phases 670–677`; leaves `v11.4`, `v11.6` `650–661`, and `v11.7` `662–669` untouched)
**Researched:** 2026-12-16
**Confidence:** HIGH (verified against live codebase crates/configs, Dec 2026 primary literature, and live web checks)

## Executive Summary

Cross-checking the December 2026 architectural critique against the live Vox codebase and web literature establishes why multi-epoch MENS training stalls and how to fix the entire hub-and-spoke pipeline upfront before launching GPU runs:

1. **Codebase vs. Critique Reconciliation:**
   - Top-level script parsing (`Parser::parse_module_script`) and ranked MCP tool filtering (`select_tools_for_turn_ranked`, `DEFAULT_RANKED_MAX_TOOLS = 20`) are **already shipped**. Do not rewrite the parser or collapse the 138+ modular crates (`layers.toml`).
   - Instead, fix the real remaining gaps: `mens/data/train/v11_vox_lang/RECIPE.md` injects legacy `import react.use_state`/`raw_class=` rows and `/recipes` collisions while starving primitives (`scroll_region` `1/8`); `HeldoutFirewall` checks 5/8-grams only; `domain-profiles.yaml` still targets `qwen3_16g` / `seq_len: 1024`; `gbnf.rs` is a 33-line expression stub; and `subagent_dispatch.rs` still allows `max_chain_depth: 5`.
   - Reconcile `v11.7` (`Phases 662–669`): adopt its **Tri-State Relative Gate (`PASS | FAIL | INCONCLUSIVE` + exact McNemar power)**, **Policy Linter**, **Tracked `contracts/mens/frozen-baselines/`**, and **3-Attempt Per-Cell Ledger (`D-1`/`D-2`)**; correct its flaws by moving the `SelectionIntent` router from Tier-2 (`0.8B` generative LoRA) into **Tier-1 (calibrated encoder `ECE < 0.06`, 0 GPU KV thrash)**, curbing spoke proliferation inside `--max-loras 4`, and expanding primary suites to `n >= 105` (`80%` power at `+12 pp`) + sealed confirmation split.

2. **Training Math & Anti-Head-Banging Pipeline (`G0..G5`):**
   - Resolve the `--use-rslora` $5.66\times$ LR multiplier trap: use standard $\alpha/r = 2.0$ for $r \in \{16, 32\}$, `all-linear` (`--lora-exclude-lm-head`), `effective_batch_seqs <= 16`, and audit `effective_lora_lr = lr * (lora_scale / 2.0)` in preflight.
   - Enforce `G0..G5` before any `>= 2B` GPU run: capability-only distillation (`G0`), deterministic Rust `build-spoke-dataset` with 100% `vox check` + VUV v2 totality + Hammer/CIPR masking (`G1`), 4-layer semantic decontamination (`G2`), hyperparameter/objective contract (`G3`), 2-min 32-step `Qwen3.5-0.8B` micro-overfit probe (`G4`), and `0.8B` `500 -> 1,500 -> 5,000` learning-curve with Epoch-1 McNemar stop (`G5`).

3. **Six-Hub Hardening & Security:**
   - Pin `vLLM >= 0.35.0` (`CVE-2026-114053`, `CVE-2026-151508`), `SGLang >= 1.0.0`, `mlx >= 0.32.5` + `mlx-lm >= 0.32.2` (banning yanked `0.31.0` & `mxfp4`), `llama.cpp > 55abc39` (banning `Q3_*`/`Q2_*`), native Candle (`:11435`, `--offline` loopback lock + `GET /v1/privacy/ledger`), and HF Hub live-endpoint gating + backdoor trigger scan.

## Phase Implications

- **Phase 670 (`SSOT-01..06`, `GATE-10..15`):** Unify MENS YAML/Handoff SSOTs, land `relative_gate.rs` + `attempt_ledger.rs` with `effective_lora_lr` preflight, and complete full `CORPUS-AUDIT`.
- **Phase 671 (`CORP-01..06`):** Land 4-layer decontamination, deterministic `build-spoke-dataset`, VUV v2 totality, Hammer/CIPR masking, and `n >= 105` suites.
- **Phase 672 (`TRIAGE-01..06`):** Land `<25 ms` RTK stdout pruning, `31/31` HIR `correction_hint`, calibrated Tier-1 encoder router, KV-safe monotonic MCP shortlisting, `SchemaShield-Lite`, and `LFM3-1.7B` / Apple `SystemLanguageModel` edge hooks.
- **Phase 673 (`CTRL-01..06`):** Land `Kernel Mode / User Mode` star topology (`max_chain_depth = 1`), Meta Rule-of-2, `BLAKE3` `tools/list` pinning, `--offline` privacy ledger, and `InjecAgent` CI gate.
- **Phase 674 (`GRAM-01..05`):** Land full-module grammar lowering (`llguidance`/GBNF/XGrammar-2), unconstrained `<think>`, and discriminator-first `": "` JSON schemas.
- **Phase 675 (`HUBS-01..07`):** Land 2-step 16-bit fusion, CVE/quant bans, live-endpoint `eval-gate`, and backdoor red-team scans across all 6 hubs.
- **Phase 676 (`CANARY-01..04`):** Land `scripts/mens-canary-pipeline.vox`, execute `v9.9` re-gate postmortem, and run `0.8B` `G4`+`G5` canary curve.
- **Phase 677 (`CANARY-05..07`):** Escalate gate-passed canary recipes up `2B -> 4B -> 9B -> 27B` under the 3-attempt ledger and prototype `vLLM v0.35.0` late-prompted aLoRA.

## Sources

- `.planning/workstreams/mens-hub-spoke-pipeline-v118/research/{STACK,FEATURES,ARCHITECTURE,PITFALLS}.md`
- `crates/vox-eval/src/corpus_stats.rs`, `crates/vox-populi/src/mens/{gate_policy.rs,hub_sync.rs,hub_card/config.rs}`, `crates/vox-populi/src/mens/tensor/{spoke_policy_guard.rs,external_serving_handoff.rs}`, `crates/vox-corpus/src/corpus/v7/decontaminate.rs`, `crates/vox-orchestrator/src/subagent_dispatch.rs`, `crates/vox-orchestrator-mcp/src/{dispatch.rs,llm_bridge/tool_selection.rs}`, `crates/vox-grammar-export/src/{gbnf.rs,x_grammar_2.rs}`, `crates/vox-quantize/src/policy.rs`.
- Literature & advisories: Schulman et al. (2025), Laskar et al. (`arXiv:2609.17848`), Spiesberger et al. (`arXiv:2602.12413`), Greenewald et al. (NeurIPS 2025), Li et al. (`arXiv:2512.17910`), Rajput (`arXiv:2609.17109`), Chattopadhyay et al. (`arXiv:2610.23342`), Tajdini et al. (`arXiv:2610.20576`), Epoch AI BFCL v4 Audit (2026), CSA *Hidden in the Adapter* (Nov 2026), vLLM `v0.35.0` (`CVE-2026-114053`, `CVE-2026-151508`), SGLang `v1.0.0`, `mlx-lm v0.32.2`, `LFM3-1.7B`, `GLiNER2.5-Decide`.
