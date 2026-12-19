---
phase: 607
verified: "2026-12-09"
status: passed
---

# Phase 607 Verification — Empirical Sequential Metal Runs

## Verification Summary

| Spoke | Suite | Base Model | Candidate Run | Base Acc | Cand Acc | Contingency (both/base/cand/fail) | McNemar p | Outcome |
|---|---|---|---|---|---|---|---|---|
| `vox-lang` | `vuv_v2_bench` | `Qwen/Qwen3.5-4B` | `mens/runs/v11-vox-lang-4b` | 5/64 (7.8%) | 0/64 (0.0%) | 0 / 5 / 0 / 59 | 0.06250 | Rejected (Regression) |
| `vox-arch` | `vox_arch_rust_bench` | `Qwen/Qwen3.5-9B` | `mens/runs/v11-vox-arch-9b` | 29/64 (45.3%) | 34/64 (53.1%) | 26 / 3 / 8 / 27 | 0.22656 | Gain (+5 items, p>=0.05) |
| `ui-interop` | `polyglot_ui_interop_bench` | `Qwen/Qwen3.5-9B` | `mens/runs/v11-ui-interop-9b` | 23/64 (35.9%) | 26/64 (40.6%) | 21 / 2 / 5 / 36 | 0.45312 | Gain (+3 items, p>=0.05) |

## Artifact Locations
- Summary JSON: `contracts/reports/mens-v11-spoke-summary.json`
- Candidate Runs:
  - `mens/runs/v11-vox-lang-4b/`
  - `mens/runs/v11-vox-arch-9b/`
  - `mens/runs/v11-ui-interop-9b/`
- Baselines:
  - `mens/runs/v103_baselines/qwen35_4b/suite_report.vuv_v2_bench.json`
  - `mens/runs/v103_baselines/qwen35_9b/suite_report.vox_arch_rust_bench.json`
  - `mens/runs/v103_baselines/qwen35_9b/suite_report.polyglot_ui_interop_bench.json`
