# Phase 662 deferred items

- **`run_gate::tests::receipt_v2` fails on this branch** (found in 662-01, 2026-12-11, not caused by
  it). The leakage gate fails closed because `mens/data/vuv_v2_bench/items.v1.jsonl` is absent here;
  it exists on `origin/main` (added by #779), and the branch is 19 commits behind. Bringing
  `origin/main` into the branch should fix it; re-run the test afterwards.
