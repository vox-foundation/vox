# Phase 662 deferred items

- **`run_gate::tests::receipt_v2` fails on this branch** (found in 662-01, 2026-12-11, not caused by
  it). The leakage gate fails closed because `mens/data/vuv_v2_bench/items.v1.jsonl` is absent here;
  it exists on `origin/main` (added by #779), and the branch is 19 commits behind. Bringing
  `origin/main` into the branch should fix it; re-run the test afterwards.

- **Four more tests share the `receipt_v2` cause** (found in 662-03, 2026-12-11): the held-out
  firewall cannot read `mens/data/vuv_v2_bench/items.v1.jsonl`, absent from this branch.
  `eval_gate::tests::check_run_always_includes_a_leakage_gate`,
  `check_run_catches_planted_vox_think_and_gsm8k_leaks_and_passes_dogfood_v6`,
  `check_run_fails_closed_on_planted_v2_leak_inside_300_token_think_via_training_manifest` and
  `run_eval_gate_writes_gate_receipt_json_on_pass`. Re-run them after `origin/main` is merged in.

- **`run_gate::tests::receipt_v2` still fails after `vuv_v2_bench` was copied in** (found in 662-06,
  2026-12-11): the leakage firewall now stops at `mens/data/vox_arch_rust_bench/items.v1.jsonl`,
  also absent from this worktree (present untracked in the main checkout). Copy that directory in
  as well before plan 08's real CLI gates.

- **`catalog::tests::test_huggingface_catalog_known_models_modern` fails** (found in 662-06,
  2026-12-11): it asserts on the live Hugging Face model listing (no Qwen2.5 present), so it depends
  on the network and the day's listing. Not touched by 662.
