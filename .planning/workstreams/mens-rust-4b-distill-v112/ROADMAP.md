# Milestone v11.2 Roadmap — `Qwen3.5-4B` Stronger-Teacher Distilled + High-Anchor Rust Spoke

**Goal:** Clear `mens/config/eval-gates-rust-v99-4b.yaml` (`>= 36/80`, one-sided paired McNemar `p < 0.05` vs `32/80` frozen base) on `Qwen/Qwen3.5-4B` by mirroring the winning `v10.3` `2B` Arm A recipe (`student base-greedy anchors + student stochastic wins + stronger-teacher rustc-verified solutions on student-failed tasks`) with `2.0x` anchor weight and gentler `lr=5.0e-6` packed SFT (`orpo_lambda=0.0`).

| Phase | Title | Status | Requirements | Scope |
|---|---|---|---|---|
| **620** | Build High-Anchor Distilled `4B` Mix | `complete` | MIX-01 | Filter `rust_direct_v2` (`Qwen4-35B`/`Qwen3.5-9B`/curated) to the `217` `4B`-failed tasks; combine with `4B` anchors (`194` @ `2.0x`) + `4B` stochastic wins (`155`) via `build-rust-spoke-mix`; verify `dropped_firewall=0`, `truncated=0`; archive provenance |
| **621** | Train, Fresh Eval & Gate `v112-rust-4b-v1` | `complete` | TRAIN-01 | Train `mens/runs/v112-rust-4b-v1` (packed SFT `λ=0.0, lr=5e-6, epochs=2, rank=16, alpha=16, --no-hf-sync`); fresh `eval-spoke` (`80` items); `eval-gate` vs `eval-gates-rust-v99-4b.yaml` |
| **622** | Diagnostic Follow-Up (If Needed) & Closeout | `complete` | CLOSE-01 | If `v1` passes: close out & pause; if `v1` misses: run 1 diagnostic-driven `v2` (`1`-epoch / `teacher-only` / `lr` adjustment), gate, close out & pause (`--no-hf-sync`) |
