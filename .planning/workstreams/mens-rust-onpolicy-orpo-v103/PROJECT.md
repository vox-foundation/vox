# Milestone v10.3 — On-Policy Rust Spoke: Verified Optimizations, ORPO, Anchors & Small-Model Canary

## What This Is

A follow-on to v9.9 (`mens-all-spokes-all-sizes-v99`) that turns the 4B Rust spoke from "beats base by a hair" into a statistically significant win, using a recipe that is proven on a smaller model first. It combines everything learned in the v9.9 4B canary series:

- the serving/plumbing fixes already verified on disk (uncommitted),
- on-policy rejection-sampled RFT (STaR), which was the first thing that beat base,
- a new on-policy ORPO preference loss built from the model's own `rustc` pass/fail outputs,
- anti-regression anchors so tuning stops breaking tasks the base already solves.

**Hard rule for this milestone:** no full training run starts until every optimization is confirmed working by unit tests, a tiny smoke train, and a serving round-trip check (Phase 608).

## Core Value

A Rust spoke adapter that beats its own frozen base on `rust_bench` with paired McNemar `p < 0.05`, produced by a recipe that was proven on a cheap canary before any expensive run.

## Context (evidence from v9.9, 2026-12-05/06)

| Run | Method | `rust_bench` | Note |
|---|---|---:|---|
| `Qwen3.5-4B` base | unadapted NF4 | `32/80` (40.0%) | frozen baseline |
| `v99-rust-4b-v4` | off-policy SFT, broken NF4 fold serving | `24/80` | adapter delta erased by `NF4(W+ΔW)` |
| `v99-rust-4b-v4` (re-served) | same adapter, fixed `NF4(W)+LoRA arm` serving | `29/80` | proves serving fix works |
| `v99-rust-4b-v6` | off-policy 35B SFT, deduped 568 tasks | `24/80` | compile errors exploded (`31→41`) |
| `v99-rust-4b-v7` | **on-policy 4B STaR RFT, 315 rows** | **`35/80` (43.75%)** | `+10/−7` vs base, McNemar `p=0.629` |

Lessons:
1. Off-policy distillation from a bigger teacher hurts an RLVR-tuned small model on Rust (it imitates idioms it can't type-check).
2. On-policy STaR helps but has no negative signal: 6 of v7's 7 regressions were compile errors, and total `compile_failed` stayed flat at 31.
3. Infra drift silently invalidated results: the plugin host loaded a stale Dec-1 dylib from `~/Library/Application Support/vox/plugins/` instead of `target/release/`.
4. `n=80` needs roughly `+11/−2` discordant pairs for `p<0.05`, so cutting regressions matters as much as adding wins.

Canary sizing (frozen `rust_bench` bases): `0.8B=0/80`, `2B=8/80`, `4B=32/80`, `9B=43/80`. 0.8B can only prove the pipeline runs; **2B is the quality canary**.

## Requirements

### Validated

- ✓ `NF4(W) + full-precision LoRA arm` serving on Metal and CUDA — v9.9 (v4 re-serve `24→29`)
- ✓ `--no-prefix-cache` wire plumbing, `profiles.rust` ChatML + system prompt + `weight_decay`/`max_grad_norm` wiring — v9.9
- ✓ HF cache-first snapshot resolution in `vox-populi::mens::hub` — v9.9 (`188` hub tests pass, `adapter_card.json` carries `base_revision`)
- ✓ 568-task exec-verified Rust 2024 bank incl. 64 hard tasks, `--dedup-best-per-task` — v9.9
- ✓ On-policy RFT sampling via `distill-rust-rft --teacher <self>` — v9.9 (`315/568` kept for 4B)

### Active

See `REQUIREMENTS.md` (LAND, GUARD, ORPO, DATA, VERIFY, CANARY, TUNE, PROMO).

### Out of Scope

- Training `0.8B`, `9B`, `27B` Rust adapters or any `harness` retrain — v9.9 Phases 587–589 own the ladder; this milestone only proves the recipe on 2B and promotes to 4B.
- HF Hub publishing — stays behind `--no-hf-sync` until a gated pass.
- Off-policy teacher distillation for Rust — falsified by v6.
- A separate reference model in VRAM (DPO-style) — ORPO is chosen because it needs none.

## Key Decisions

| Decision | Rationale | Outcome |
|---|---|---|
| New workstream `mens-rust-onpolicy-orpo-v103`, phases start at 605 | Project already initialized; `v100`–`v102` names in use by other sessions | — Pending |
| ORPO over DPO | Monolithic loss, no reference model in VRAM on a 4B/Metal budget | — Pending |
| Qwen3.5-2B is the quality canary; 0.8B only for pipeline smoke | 2B base `8/80` leaves measurable headroom; 0.8B is `0/80` | — Pending |
| Training is blocked behind Phase 608 confirmation gate | User directive: confirm every optimization works before any full run | — Pending |
| Pause after 4B promotion; no ladder continuation | Carry-over user directive from v9.9 | — Pending |
| Commits of verified work are made by the user/driver, not the agent | Shared working tree with other sessions (`AGENTS.md` / `00-core` git rule) | — Pending |

## Evolution

This document evolves at phase transitions and milestone boundaries.

**After each phase transition** (via `/gsd-transition`):
1. Requirements invalidated? → Move to Out of Scope with reason
2. Requirements validated? → Move to Validated with phase reference
3. New requirements emerged? → Add to Active
4. Decisions to log? → Add to Key Decisions
5. "What This Is" still accurate? → Update if drifted

**After each milestone** (via `/gsd-complete-milestone`):
1. Full review of all sections
2. Core Value check — still the right priority?
3. Audit Out of Scope — reasons still valid?
4. Update Context with current state

---
*Last updated: 2026-12-06 after initialization*
