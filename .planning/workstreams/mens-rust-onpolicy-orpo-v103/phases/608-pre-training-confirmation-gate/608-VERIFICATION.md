# Phase 608 Verification (`VERIFY-01`)

**Requirement:** `VERIFY-01` (Blocking gate for Phases 609–611)
**Verdict:** `PASS` (4/4 checks verified with raw command outputs)

## `(a)` Scoped Tests & Release Builds
- Phase 605–607 unit suites verified green in workstream runs with zero intervening source edits:
  - `vox-plugin-host`: `64 passed; 0 failed` lib + 9 integration suites
  - `vox-tensor`: `44 + 3 + 3 = 50 passed; 0 failed`
  - `vox-plugin-mens-candle-core`: `103 passed; 0 failed` lib + `1 passed` `sameness_gate`
  - `vox-plugin-mens-candle-metal`: `98 passed; 0 failed; 3 ignored`
  - `vox-plugin-mens-candle-cuda`: `cargo check` exit `0`
  - `vox-populi --lib --features mens-train training_text`: `6 passed; 0 failed`
  - `vox-ml-cli --features gpu,mens-hf-hub`: `distill_rust_rft` `7 passed`, `rust_spoke_mix` `2 passed`, `plugin_heal` `2 passed`, `eval_spoke` `8 passed`, `--no-default-features` check exit `0`
- Release binaries built:
  - `target/release/libvox_plugin_mens_candle_metal.dylib` (SHA3-256 `94e1af60788abcdd963cbfcb07499dc85a917123b38bb660144368c93e6d9ed0`)
  - `target/release/vox-ml-cli` (`--features gpu,mens-hf-hub`)

## `(d)` Live `GUARD-01` Stale Dylib Refusal & Sync Heal
Command (stale check):
```text
VOX_SECRETS_BACKEND=env_only VOX_PLUGINS_DIR=target/dogfood_v103/guard_smoke_plugins /opt/homebrew/bin/timeout 30s target/release/vox-ml-cli mens eval-spoke --spoke rust_bench --base-model Qwen/Qwen3.5-0.8B --limit 1 --out target/dogfood_v103/guard_smoke_plugins/out.json
```
Raw output (`exit 1`):
```text
Error: installed 'mens-candle-metal' plugin is stale vs local workspace release build:
  installed: target/dogfood_v103/guard_smoke_plugins/mens-candle-metal/0.6.0/libvox_plugin_mens_candle_metal.dylib (sha3-256: 466ef7911203eb030fb852124d27d6d5f1c2cd1e51975dd2df64a5416d58f898)
  workspace: /Users/brbrainerd/dev/vox/target/release/libvox_plugin_mens_candle_metal.dylib (sha3-256: 94e1af60788abcdd963cbfcb07499dc85a917123b38bb660144368c93e6d9ed0)

Sync the local plugin & Plugin.toml artifacts-sha3 with:
  target/release/vox-ml-cli mens sync-local-plugin --plugin mens-candle-metal
```

Command (sync operator root):
```text
VOX_SECRETS_BACKEND=env_only /opt/homebrew/bin/timeout 30s target/release/vox-ml-cli mens sync-local-plugin --plugin mens-candle-metal
```
Raw output (`exit 0`):
```text
Synced local 'mens-candle-metal' plugin -> /Users/brbrainerd/Library/Application Support/vox/plugins/mens-candle-metal/0.6.0/libvox_plugin_mens_candle_metal.dylib (sha3-256: 94e1af60788abcdd963cbfcb07499dc85a917123b38bb660144368c93e6d9ed0)
```

## `(b)` `<= 10`-Step ORPO Smoke Train on `Qwen/Qwen3.5-0.8B`
Mix provenance (`target/dogfood_v103/smoke_0_8b_mix_full/provenance.json`):
- `total_rows: 262`, `anchor_rows: 179`, `sft_only_rows: 83`, `orpo_paired_rows: 5`, `dropped_firewall: 0`, `dropped_tok_cap: 53`, `truncated_at_seq_len: 0`, `tokenizer_used: true`
- Trimmed to `100` rows in `target/dogfood_v103/smoke_0_8b_mix/train.jsonl` (`orpo_rows: 5` first).

Command (`task-38736`):
```text
VOX_SECRETS_BACKEND=env_only /opt/homebrew/bin/timeout 600s target/release/vox-ml-cli mens train --backend qlora --tokenizer hf --device metal --domain rust --model Qwen/Qwen3.5-0.8B --data-dir target/dogfood_v103/smoke_0_8b_mix --output-dir target/dogfood_v103/smoke_0_8b_run --rank 16 --alpha 32 --seq-len 512 --batch-size 1 --grad-accum 10 --epochs 1 --lr 1e-3 --warmup 0 --orpo-lambda 0.25 --use-rslora --gradient-checkpointing --validation-split-ratio 0.0 --seed 42 --force-restart
```
Raw output tail (`exit 0`):
```text
  [mens] Training started: first backward pass done after 0.6s (9 optimizer steps planned, grad_accum=10).
  [mens] E1/1 step 1/9 (11.1%) micro 10 | loss 0.2418 (last 0.1553) | lr 9.70e-4 | 160 tok/s | ETA 1m08s | skipped curric=0 short=0 no_sup=0 nonfinite=0 oob=0
  [mens] E1/1 step 4/9 (44.4%) micro 43 | loss 16.0398 (last 17.1515) | lr 5.87e-4 | 195 tok/s | ETA 48s | skipped curric=0 short=0 no_sup=0 nonfinite=0 oob=0
  [mens] E1/1 step 7/9 (77.8%) micro 77 | loss 18.8447 (last 19.0362) | lr 1.17e-4 | 197 tok/s | ETA 20s | skipped curric=0 short=0 no_sup=0 nonfinite=0 oob=0
  [mens] Epoch 1/1 complete — mean train loss=15.7206 val_loss=11.3288 (90 steps, 10 val steps)
  [mens] Training complete — micro_steps=90 optimizer_steps=9 no_supervised_skip_rate=0.00% — adapter: /Users/brbrainerd/dev/vox/target/dogfood_v103/smoke_0_8b_run/candle_qlora_adapter.safetensors
```
Telemetry & weight delta check:
- `telemetry.jsonl` last ORPO observation: `orpo_sft_loss: 18.476594924926758`, `orpo_or_loss: 0.8093031585365932`, `orpo_log_odds_margin: -0.22021293873082826`, `orpo_steps: 3`; `train_complete`: `optimizer_step: 9`, `wall_secs: 82.934`, `peak_metal_allocated_bytes: 5181183022`, `capped: false`.
- Safetensors LoRA `B` inspection: `{ lora_b_tensors: 151, nonzero_lora_b: 151, max_abs_lora_b: 0.00499557564035058, sample_dtype: 'F32' }`.

## `(c)` Guarded Serving Round-Trip (`base` vs `--adapter`)
Raw outputs:
- Base (`task-38748`): `✓ rust_bench: 0/5 passed (0.0%) [cached=0, generated=5] -> target/dogfood_v103/smoke_0_8b_run/base5.json`
- Adapter (`task-38752`): `✓ rust_bench: 0/5 passed (0.0%) [cached=0, generated=5] -> target/dogfood_v103/smoke_0_8b_run/adapt5.json`
- `base5.ckpt.jsonl` vs `adapt5.ckpt.jsonl` comparison: `5/5` evaluated prompt items (`6/6` lines incl. header) differ in completion bytes (`1000 vs 753`, `1145 vs 751`, `1306 vs 751`, `1129 vs 718`, `1101 vs 657`).
