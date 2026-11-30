# Phase 567 Summary & Verification: `4B` (`v6`) Completion Gate, Full-`166` `dogfood_v7` Pilot & Adaptive Routing Decision

**Status:** PASSED (`3/3` requirements verified: `ROUTE-01..03`)

## Verified Deliverables

1. **`ROUTE-01` — `4B` (`dogfood_v6`) Gate & Release (`v2`):**
   - `4B` completed 2 epochs naturally (`mean train loss = 0.1174`, `val_loss = 0.1909`).
   - Passed all 5 blocking gates (`42/52 = 80.8%` `heldout_bench`, **`89/166 = 53.6%` `heldout_bench_v2`**, `gsm8k_think` `81.2%` [+9.4 pp], `math500_think` `52.3%` [+18.8 pp], `vox_think` `67.2%` [+6.3 pp], 6-suite containment clean), merged, card-linted, and pushed as `v2` (`660733982495a45cd597590c7b46adaaaaae6c1d`).
2. **`ROUTE-02` — Full-`166` Baselines & `0.8B` `dogfood_v7` + `W-BFD` Pilot:**
   - Scored `0.8B` (`v6`: `29/166`), `2B` (`v6`: `40/166`), `4B` (`v6`: `89/166`), and `9B` (`v4`: `71/166`) on full `166`-task `heldout_bench_v2`.
   - Trained `0.8B` on `target/dogfood_v7` (`seq_len = 2048`, `W-BFD`) in `8,839.3s` vs `20,315.7s` (`-56.5%` wall time, `306` vs `926` steps, `13,341` vs `18,031` MB peak), passing all 5 blocking gates (`heldout_bench` `43/52 = 82.7%`, `heldout_bench_v2` `28/166 = 16.9%`, `vox_think` `21.9%` [+6.3 pp over `v6`]).
3. **`ROUTE-03` — Branch B (`CONFIRM_9B_27B_DIRECT`) Locked:**
   - Recorded in [mens-v96-routing-decision.json](../../../../contracts/reports/mens-v96-routing-decision.json): exact statistical equivalence on `166`-task `v2` (`gains = 10`, `losses = 11`, $p = 1.000$) + `-56.5%` training time triggers Branch B (promote already-trained `0.8B-v7` as `v4`, keep `2B` `v3` & `4B` `v2`, and confirm `9B` & `27B` directly on `dogfood_v7`).
