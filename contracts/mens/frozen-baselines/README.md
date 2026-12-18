# `contracts/mens/frozen-baselines/` — Cached Frozen Base-Model Evaluation Receipts (`D-2`)

This directory stores cached base-model evaluation receipts used by the `v11.8` paired relative promotion gate (`crates/vox-eval/src/relative_gate.rs`) and attempt ledger (`crates/vox-eval/src/attempt_ledger.rs`).

## Purpose & Invariance Rule

1. **Evaluate base once per frozen suite digest (`D-2`):** Base checkpoints (`base_model` pinned at `base_commit_sha`) are deterministic under frozen inference settings (`temperature: 0.0`, `seed: 42`). Once a base checkpoint is evaluated against a frozen suite digest (`suite_digest`), its per-item pass vector is recorded here and **reused** across all challenger runs, ablation cells, and `AttemptStatus::ReGateOnly` gate re-evaluations.
2. **Cache key & invalidation:** A receipt is valid if and only if:
   - `base_model` and `base_commit_sha` match the pinned base checkpoint in `contracts/mens/domain-profiles.yaml` / `RelativeGatePolicy::base_pin`, AND
   - `suite_digest` matches the frozen manifest digest in [`contracts/eval/heldout-digests.v2.json`](../../eval/heldout-digests.v2.json) (for `v118_powered` suites) or [`contracts/eval/heldout-digests.v1.json`](../../eval/heldout-digests.v1.json) (for immutable `v1` suites).
3. **No silent drift:** Editing any held-out suite item changes its `xxh3_128` suite digest and item-level BLAKE3 digests, automatically invalidating stale receipts and forcing a single clean base re-evaluation before paired McNemar (`n >= 105`), Newcombe non-inferiority, or Holm-Bonferroni gating may run.
4. **Zero training contamination:** Every suite referenced here sets `training_eligible: false` and is guarded by the 4-layer `HeldoutFirewall` (`crates/vox-corpus/src/corpus/v7/decontaminate.rs`).

## Filename Convention

```text
<spoke>__<base_model_slug>__<suite>__<digest>.json
```

Where:
- `<spoke>`: Canonical spoke ID from `contracts/mens/spoke-scope-policy.v1.yaml` (e.g., `vox-lang`, `harness`, `vox-arch`, `ui-interop`).
- `<base_model_slug>`: Filesystem-safe lowercase slug of `base_model` (e.g., `qwen3.5-0.8b`, `qwen3.5-4b`, `qwen3.5-9b`).
- `<suite>`: Frozen suite identifier (e.g., `vuv_v2_powered_105`, `vox_arch_powered_105`, `polyglot_interop_powered_105`, `harness_powered_105`, `rust_powered_105`, `humaneval_vox_control`).
- `<digest>`: Short hex prefix or canonical digest token matching `suite_digest` (e.g., `xxh3_128_<16hex>` or `<blake3_prefix>`).

## Required Receipt Schema

Every receipt JSON file MUST contain these exact top-level fields:

| Field | Type | Description |
|---|---|---|
| `base_model` | `string` | Hugging Face / local canonical model ID (e.g., `"Qwen/Qwen3.5-0.8B"`). |
| `base_commit_sha` | `string` | Exact immutable Hugging Face commit SHA / checkpoint digest pinned for the base model. |
| `suite` | `string` | Frozen suite identifier matching `contracts/eval/heldout-digests.v2.json` (or `.v1.json`). |
| `suite_digest` | `string` | Canonical suite file digest (`"xxh3_128:<32hex>"` or `"blake3:<64hex>"`) verified before use. |
| `per_item_pass` | `array<bool>` | Ordered per-item pass/fail vector aligned 1:1 with the JSONL rows of `suite` (required for exact paired McNemar `b`/`c` discordant counts). |
| `n` | `integer` | Total evaluated item count (`per_item_pass.len()`; `>= 105` for primary powered suites, `>= 36` for sealed confirmation splits, `>= 48` for `humaneval_vox_control`). |
| `pass_count` | `integer` | Count of `true` entries in `per_item_pass`. |
| `pass_rate` | `number` | Marginal pass rate `pass_count / n` in `[0.0, 1.0]`. |
| `recorded_at_utc` | `string` | RFC 3339 UTC timestamp when the base evaluation completed (e.g., `"2026-12-17T06:00:00Z"`). |

## Example Receipt

```json
{
  "base_model": "Qwen/Qwen3.5-0.8B",
  "base_commit_sha": "7c9d2e4f8a1b0c3d5e6f7a8b9c0d1e2f3a4b5c6d",
  "suite": "vuv_v2_powered_105",
  "suite_digest": "xxh3_128:0123456789abcdef0123456789abcdef",
  "per_item_pass": [true, false, true],
  "n": 108,
  "pass_count": 52,
  "pass_rate": 0.48148148148148145,
  "recorded_at_utc": "2026-12-17T06:00:00Z"
}
```
