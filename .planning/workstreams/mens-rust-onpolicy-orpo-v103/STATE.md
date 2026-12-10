---
gsd_state_version: "1.0"
milestone: v10.3
milestone_name: On-Policy Rust Spoke — Verified Optimizations, ORPO, Anchors & Small-Model Canary
status: milestone_complete
last_updated: "2026-12-08T22:05:00.000Z"
last_activity: 2026-12-08
progress:
  total_phases: 7
  completed_phases: 7
  total_plans: 7
  completed_plans: 7
  percent: 100
---

# Project State

## Current Position

Phase: 611 of 605–611 (Promote to `Qwen3.5-4B` & Pause) — COMPLETE (PAUSED FOR USER REVIEW)
Plan: 611-01
Status: Milestone v10.3 complete (`7/7` phases); `2B` canary & Arm A passed (`18/80`, `p=0.00317`); `4B` promotion `v103-rust-4b-v1` documented gate miss (`34/80`, `42.5%` vs `32/80` base, `gains=8, losses=6, p=0.39526`); paused with `--no-hf-sync`.
Last activity: 2026-12-08 — Closed out Phase 611 (`611-01-SUMMARY.md`, `611-VERIFICATION.md`) and paused for user review.

## Progress

**Phases Complete:** 7 / 7

## Blockers / Gates

- Hard Pause active after Phase 611. Awaiting user decision on next step (e.g. `4B` `v2` with lower LR / stronger anchor weight / `4B`-native ORPO pairs already on disk, or stopping here).

## Session Continuity

**Active Branch:** `feat/v9.9-all-spokes-all-sizes`
**Locked 2B Winner:** `v103-rust-2b-arm-a` (`orpo_lambda=0.0, anchor_weight=1.0, include_orpo_pairs=false`, `18/80`, `gains=11, losses=1, p=0.00317`)
**4B Promotion:** `mens/runs/v103-rust-4b-v1` (`34/80`, `42.5%`, `gains=8, losses=6, p=0.39526`, `eval-gate` exit `1`) and `mens/runs/v103-rust-4b-v2` (ORPO `λ=0.15, anchor=2.0, lr=5e-6`: `31/80`, `38.8%`, `gains=5, losses=6, p=0.72559`, `eval-gate` exit `1`); 5/6 regressions identical across both runs vs Dec 3 frozen base.
