# Requirements: Milestone `v11.5` — Mens Smart-Tuning Pipeline (`mens-smart-tuning-pipeline-v115`)

## Reference-Anchored QLoRA Objectives (`REF`)

- [x] **REF-01**: Trainer can evaluate exact frozen-base model outputs (`ΔW = 0`) in place via `qlora_rs::with_lora_disabled` / `is_lora_disabled` across all three `QuantizedLinear` entrypoints (`forward`, `forward_padded_gemm`, `forward_f32_head`) without duplicating base weights or leaking bypass state on panic.
- [x] **REF-02**: Trainer supports chunked (`CE_ROW_CHUNK_SIZE = 256`) full-vocabulary forward KL-to-Base regularization `D_KL(pi_ref || pi_theta)` (`--kl-beta >= 0`) on unpacked and packed SFT forwards, computing exact frozen-reference log-softmax per chunk without materializing full `[seq, vocab]` logits and producing matching `loss_scalar` across `NoGradPreflight`, `EagerTape`, and `Checkpointed` plus matching gradients (`<= 1e-4`) between `EagerTape` and `Checkpointed` under `grad_accum > 1` and `sequence_packing`.
- [x] **REF-03**: Trainer supports Reference-Anchored Preference Optimization (`RPO`, `--dpo-beta > 0` with `--orpo-lambda > 0`) in `orpo.rs`, subtracting frozen-base masked per-token NLL (`nll_ref_w`, `nll_ref_l` computed under `with_lora_disabled` prior to retaining checkpoint segments) using branch-split `softplus(-delta)`, optionally adding `kl_beta * KL(chosen)` to the `chosen` SFT+KL anchor while keeping pure `kl_beta = 0.0` NLLs for the preference margin, and preserving legacy reference-free ORPO when `dpo_beta == 0.0`.
- [x] **REF-04**: `LoraTrainingConfig` (core + populi), field-tagged `finetune_contract_digest`, `fingerprint_file_with_objective` checkpoint resume guard, and `vox-ml-cli` (`--kl-beta`, `--dpo-beta`) validate finiteness/non-negativity (`validate_smart_tuning()`, rejecting negative/NaN/Inf values, `dpo_beta > 0 && orpo_lambda <= 0`, and non-`local` cloud targets) and preserve byte-identical default JSON serialization via `skip_serializing_if`.

## Corrective Span Alignment & Diff Token Weighting (`SPAN`)

- [x] **SPAN-01**: `vox_tensor::data::SyntaxSpan.kind` carries `#[serde(default)]` so legacy or minimal span JSONL rows never fail deserialization silently, and `align_syntax_spans_to_tokens` ignores non-finite or `<= 0.0` span weights.
- [x] **SPAN-02**: `build_token_mask_vec` indexes `tw.get(i + 1)` to match causal target `ids[i + 1]`, and `encoding.rs` rebases response-relative `SyntaxSpan` byte offsets using verified structural suffix matching (`text.get(asst_start..asst_end) == Some(raw_response)`).
- [x] **SPAN-03**: `run_masked_ce_with_head` keeps self-normalized weighted denominator `mask_sum` consistent across unpacked, packed, and `token_norm_window_scale` paths while reporting true unweighted active token count in `supervised_tokens`.
- [x] **SPAN-04**: `rust-spoke-mix` supports `--diff-focus-weight >= 1.0`, firewall-checking `rejected` even when `--include-orpo-pairs` is off and emitting disjoint UTF-8 byte `syntax_spans` (`"kind": "diff_focus"`) over non-LCS inserted/modified post-`</think>` lines in `chosen`.

## Compiler-Diagnostic Self-Repair & Stratified Mix Balance (`RFT`)

- [x] **RFT-01**: `vox-corpus` provides `verify_standalone_rust_2024_compile_only(impl_code: &str, timeout: Duration)` (taking no `test_code` parameter, running `scan_forbidden` + `syn::File` `scan_ast_forbidden` before `rustc` in an exclusive `0o700` random `SandboxDir` with file-backed stdio and `--error-format=short --color=never`, remapping sandbox paths to `src/lib.rs`, capping diagnostics to `<= 1,200` chars) and strips bare `#[test]` functions and semicolon `#[cfg(test)]` items safely in `strip_cfg_test_and_doctests`.
- [x] **RFT-02**: `distill-rust-rft --compiler-repair` (disabled when `--anchors-only`) triggers a post-loop leak-free repair turn after single-turn attempts fail with `ParseFail` or `CompileFail` (falling back to a signature-only hint when standalone `rlib` compiles cleanly), normalizes repaired responses to `direct_code` (`<think>\n\n</think>`), firewalls `task.user_prompt` + `task.signature` and `parsed0`, attaches firewalled/token-valid `parsed0` as `rejected`, and sets `winning_attempt >= Some(1)`.
- [x] **RFT-03**: If Attempt 0 `parsed0` exceeds `max_keep_tokens` or hits `HeldoutFirewall`, `--compiler-repair` still retains a valid repaired `chosen` solution while omitting `rejected`.
- [x] **RFT-04**: `rust-spoke-mix` supports `--max-anchor-ratio <0.0..1.0>` and `--seed <u64>`, capping post-filter anchors to `floor(H * r / (1.0 - r))` via deterministic `BTreeMap` family buckets sorted by `(vox_crypto::fast_hash(seed || 0xFF || prompt), task_id)` with backward-compatible provenance fields.

## Parity Gates, Plugin Sync & Architecture SSOT (`GATE`)

- [x] **GATE-01**: `vox-tensor` (`51/51`), `vox-plugin-mens-candle-core` (`116/116` + `sameness_gate` `1/1`, exercising `qlora_rs::with_lora_disabled`), `vox-plugin-mens-candle-metal` (`98/98`), `vox-plugin-mens-candle-cuda` (`cargo check` `0` errors), `vox-populi --features mens-train` (`7/7`), `vox-corpus` (`5/5`), and `vox-ml-cli --features gpu,mens-hf-hub --lib` (`577/577` + default-feature `cargo check` `0` errors) pass 100% via TDD `RED -> GREEN -> REFACTOR`.
- [x] **GATE-02**: Release `vox-ml-cli` and `vox-plugin-mens-candle-metal` build cleanly and `mens sync-local-plugin --plugin mens-candle-metal` updates and ABI-verifies the local plugin host dylib (`sha3-256: 08130eb03983188e46f1711fbc1fe3a6ca556a4ea27dedc72cac5ebe03b176f9`) with zero Mens `Cargo.toml` or `kb-facet-backlog.v1.yaml` drift.
- [x] **GATE-03**: Architecture SSOT page (`docs/src/architecture/mens-smart-tuning-pipeline-ssot-2026.md`) documents the empirical `4B` findings, mathematical formulations (chunked full-vocab forward KL, RPO, self-normalized diff spans, leak-free compiler repair), exact `clap` CLI recipe, and valid KB frontmatter, passing `vox-doc-pipeline --lint-only`.

## Out of Scope (This Milestone)
- Multi-hour GPU ladder retraining runs (deferred until after pipeline verification completes, per operator directive *"favoring the creation of smarter-tuned models over training right now"*).
- Hugging Face Hub uploads (`--no-hf-sync` enforced).
- New crate dependencies (`Cargo.toml` / `Cargo.lock` untouched across all Mens crates).

## Traceability

| Requirement | Phase | Status |
|---|---|---|
| `REF-01`..`REF-04` | Phase 646 | Complete (`GREEN`) |
| `SPAN-01`..`SPAN-04` | Phase 647 | Complete (`GREEN`) |
| `RFT-01`..`RFT-04` | Phase 648 | Complete (`GREEN`) |
| `GATE-01`..`GATE-03` | Phase 649 | Complete (`GREEN`) |
