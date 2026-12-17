# Milestone v11.3 Roadmap — `Qwen3.5-4B` Scaled Pure On-Policy Rust Bank (`+800` Tasks)

**Goal:** Clear `mens/config/eval-gates-rust-v99-4b.yaml` (`>= 36/80`, one-sided paired McNemar `p < 0.05` vs `32/80` frozen base) on `Qwen/Qwen3.5-4B` by expanding the curated `rustc`-verified Rust 2024 task bank by `+800` disjoint tasks (`568 -> 1,368`, `0` `HeldoutFirewall` overlap), harvesting pure-`4B` on-policy solutions (`~750–900` kept rows), and training packed SFT (`orpo_lambda=0.0`, `--no-hf-sync`).

| Phase | Title | Status | Requirements | Scope |
|---|---|---|---|---|
| **625** | Expand Rust 2024 Task Bank (`bank_v113`, `+800` tasks) | `complete` | BANK-01 | Add `bank_v113` (10 domain modules, `>= 800` verified Rust 2024 tasks) + `all_rust_v113_candidates()` + `--bank v113` in `distill-rust-rft`; prove 100% `rustc --edition 2024 --test` pass and `0` `HeldoutFirewall` overlaps |
| **626** | Pure-`4B` On-Policy RFT Harvest on `bank_v113` | `complete` | RFT-01 | Seed `target/dogfood_v113/rust_onpolicy_4b_rft/distill_ckpt.jsonl` from v10.3 (`568` tasks, `351` kept) and run `distill-rust-rft --bank v113 --teacher Qwen/Qwen3.5-4B` on the `800` new tasks (`858/1,368` kept) |
| **627** | Build Scaled Pure-`4B` Mix & Train `v113-rust-4b-v1` | `complete` | TRAIN-01 | Build `target/dogfood_v113/rust_4b_scale_mix` (`856` rows, `0` firewall overlap, `0` truncation, provenance archived) and train `mens/runs/v113-rust-4b-v1` (packed SFT `λ=0.0, lr=1.0e-5, epochs=2, rank=16, alpha=16, --no-hf-sync`, `val_loss=0.0346`) |
| **628** | Fresh Eval, Gate & Closeout | `complete` | GATE-01 | Fresh `eval-spoke` (`30/80`, `37.5%`) + `eval-gate` (`gains=6, losses=8, p=0.78802`, exit `1`), wrote `SUMMARY.md`, updated memory, and paused |
