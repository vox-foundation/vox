# Milestone v10.3 Requirements — On-Policy Rust Spoke

## Land & Guard (Phase 605)

- **LAND-01:** All v9.9-verified, currently uncommitted fixes are reviewed and committed as scoped commits (serving `NF4(W)+LoRA arm`, prefix-cache plumbing, `profiles.rust` ChatML/prompt/hyperparam wiring, `hub.rs` cache-first resolution, `rust2024_hard.rs` + dedup, provenance reports), with their scoped tests green at commit time. Commits are made by the user/driver, not the agent.
- **GUARD-01:** `eval-spoke`, `mens train`, and `distill-rust-rft` refuse to run (or fail loudly) when the installed `mens-candle-metal` plugin dylib's SHA3 differs from the freshly built `target/release/libvox_plugin_mens_candle_metal.dylib`, and a documented one-command install path updates the dylib and its `Plugin.toml` `artifacts-sha3` together.

## ORPO (Phase 606)

- **ORPO-01:** `distill-rust-rft` records failing attempts (`rejected` text + `rustc` failure class) alongside the winning attempt, so each task with mixed outcomes yields `(prompt, chosen, rejected)` triples from the same model; checkpoint-resumable and firewall-checked like existing rows.
- **ORPO-02:** `candle_qlora_train` (Metal; CUDA compile-parity) supports an ORPO objective: `L = L_SFT(chosen) + λ · −log σ(log odds(chosen) − log odds(rejected))`, using length-normalized sequence log-probs over assistant tokens only, with `λ` configurable (`--orpo-lambda`, default off).
- **ORPO-03:** ORPO is covered by unit tests: loss matches a hand-computed reference on a toy model; `λ=0` reproduces plain SFT loss bit-for-bit; gradients push chosen log-prob up and rejected down; padding/packing never leaks across chosen/rejected.

## Data (Phase 607)

- **DATA-01 (anchors):** An anchor set is built from tasks the target size's **base** solves greedily (its own greedy outputs, `rustc`-verified), mixed into training at a configurable weight to prevent regressions on already-solved tasks.
- **DATA-02 (STaR round 2):** On-policy sampling can retry only previously unsolved tasks (`--retry-failed`) with more attempts/higher temperature, appending to the same checkpoint without re-sampling solved tasks.
- **DATA-03 (mix + provenance):** A single mix builder produces the training dir (SFT rows + anchors + ORPO pairs) with a provenance JSON reporting counts per source, `0` firewall overlap against all held-out suites incl. the 80 `rust_bench` items, and `0` token-cap truncation at `seq_len=1024`.

## Verify Before Training (Phase 608 — blocking gate)

- **VERIFY-01:** Before any full training run: (a) all scoped unit tests for touched crates pass; (b) a smoke train of ≤10 optimizer steps on `Qwen3.5-0.8B` completes with finite SFT and ORPO loss components and a non-zero LoRA delta; (c) a serving round-trip on the smoke adapter loads through the guarded plugin and produces outputs that differ from base on a fixed prompt set; (d) GUARD-01 passes. Any failure blocks Phases 609–611.

## Canary (Phase 609)

- **CANARY-01:** A `Qwen3.5-2B` Rust adapter trained with the combined recipe (on-policy STaR + anchors + ORPO, data harvested from 2B itself) is evaluated on `rust_bench` (`temperature=0`, `seed=42`, `max_tokens=1024`, fresh — no `--resume`) and gated against the frozen 2B base (`8/80`) via a new `mens/config/eval-gates-rust-v103-2b.yaml`, with McNemar computed by `eval-gate`.

## Improve (Phase 610)

- **TUNE-01:** A small, pre-registered ablation grid on 2B (e.g. ORPO `λ ∈ {0, 0.1, 0.5}` × anchor weight `∈ {0, 1}`) is run only after CANARY-01 produces a valid result; the chosen recipe and every arm's score, compile-error counts, and regressions-vs-base are recorded in a research doc under `docs/src/architecture/` with valid frontmatter.

## Promote (Phase 611)

- **PROMO-01:** The chosen recipe is applied to `Qwen3.5-4B` (reusing the v9.9 4B on-policy data where valid, plus 4B rejected pairs and anchors) and passes `mens/config/eval-gates-rust-v99-4b.yaml` (`>= 36/80`, McNemar `p < 0.05` vs `32/80`). Work then **pauses for user review**; no ladder continuation or HF sync.

## Traceability

| Requirement | Phase |
|---|---|
| LAND-01, GUARD-01 | 605 |
| ORPO-01, ORPO-02, ORPO-03 | 606 |
| DATA-01, DATA-02, DATA-03 | 607 |
| VERIFY-01 | 608 |
| CANARY-01 | 609 |
| TUNE-01 | 610 |
| PROMO-01 | 611 |
