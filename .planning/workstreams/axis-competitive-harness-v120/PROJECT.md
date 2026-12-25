# Competitive Axis Harness (v12.0)

## What This Is

A product milestone for **Vox Axis** (the Tauri GUI + orchestrator harness) to reach parity with Warp/Oz, Cursor, Claude Code, Codex, and Antigravity on polish and control—then beat them on free multi-API orchestration, parallel agent density, an editable task cockpit, a risk dial that goes further than peers, and unified observability—with mandatory before/after CV proof.

## Core Value

The user can **see, edit, and steer** multi-agent work as easily as Warp/Cursor, while **staying on free tokens across providers by default**, dialing risk higher than peer harnesses when they choose, and never losing the trail (receipts + river).

## Current Milestone: v12.0 Competitive Axis Harness

**Goal:** Ship Axis as a competitive agent harness cockpit: editable tasks, parallel-by-default agents, free multi-API product surface, risk dial + receipts, unified observability river—proven with frozen CV before/after.

**Target features:**
- Editable task cockpit (list/DAG, reorder, split, pin, doubt, verify)
- Parallel agents by default (spawn density, isolation, lifecycle UI)
- Free-tier multi-API orchestrator as first-class product surface
- Risk dial beyond peer defaults + sealed receipts
- Unified observability river/command surface
- Harness-critical polish + Wave −1/after CV proof (`artifacts/axis-overhaul`)

## Requirements

### Validated (foundation already in tree)

- ✓ Hopper task RPCs (list/edit/rename/reorder/cancel/doubt/verify/approve) — v2.1–v2.2
- ✓ Free-by-default / Economy cost preference + usage budgets — free-by-default audit
- ✓ `decide()` routing funnel + FreeTier path + risk posture decoupling — v11.3+
- ✓ 4-dimension risk matrix + HITL escalation — orchestrator runtime
- ✓ SOTA agent loop (ranked tools, repair cascade, cache breakpoints) — v2.7–v3.2
- ✓ Chat execution rail + plan panel + task ledger sync — v2.1 / v3.2
- ✓ Concilium / Populi causal swarm stamps — v7.6
- ✓ Axis harness river **design** SSOT — architecture doc (implementation incomplete)
- ✓ UI overhaul plan + Antigravity DAG — `docs/plans/vox-axis-ui-overhaul/`
- ✓ Honest spoke gates + prediction engine — v11.7 phases 662–664

### Active (this milestone)

- [ ] Always-on editable task cockpit as primary control plane
- [ ] Parallel agent fan-out as habitual default with isolation + lifecycle UI
- [ ] Free multi-API pool meters, selection explain, zero-surprise fallback UX
- [ ] Risk dial past peer defaults with plain-English consequences + sealed receipts
- [ ] Single observability river (tools, tokens, free-pool, risk, children, receipts)
- [ ] Harness-critical surface polish + CV before/after proof required to ship

### Out of Scope

- Full 38-surface Roman UI overhaul — only harness-critical polish tied to pillars + CV
- Completing v11.7 spoke training (Predict/Shell/Polyglot/Router) — separate workstream
- Competitive vendor scorecard JSON naming Warp/Cursor/etc. — deferred
- Dedicated local↔cloud/mesh coordination marketing pillar — deferred (use existing lifecycle)
- Monetized cloud agent hosting — FOSS local-first remains core

## Context

**Competitors (Dec 2026):** Warp/Oz (cloud+local child agents, confirmation cards, lifecycle inbox, terminal polish); Cursor (diff/review, Composer); Claude Code (CLI loop, permissions, plan mode, skills); Codex (sandbox, multi-agent skills); Antigravity (parallel DAG workers, critic/CV).

**Axis gap:** Backend depth exceeds peers; **product surface** lags—task cockpit not always-on, parallel not habitual, free-pool not felt, river still design, Sub-Agents routes to Concilium compatibility, Harness panel still redirect empty state.

**Proof path:** `docs/plans/vox-axis-ui-overhaul/` Wave −1 baseline → after contact sheets in `artifacts/axis-overhaul/` (PNGs not committed; REPORT.md + JSON are).

## Constraints

- **AGENTS.md:** VoxLang automation, no `cargo fmt --all`, secrets via Clavis, LLM via `vox_actor_runtime::llm`, no archive reads, layers.toml edges USER-AUTHORIZED-ONLY
- **CI:** Hosted is gate; local only touched crates; no untargeted Vitest
- **Screenshots:** Outside allowlist forbidden; evidence via artifacts path + allowlist
- **FOSS:** Free-tier multi-API must work offline-capable with local/MENS fallback
- **Risk:** Higher risk must never silently disable audit/receipts

## Key Decisions

| Decision | Rationale | Outcome |
|----------|-----------|---------|
| Workstream `axis-competitive-harness-v120` | Isolate major product bar from Mens spoke training | — Pending |
| Capability + polish waves + CV proof required | User done-bar | — Pending |
| Free multi-API as product surface | Differentiator vs closed harnesses | — Pending |
| No full 38-surface overhaul in v12.0 | Focus harness-critical surfaces | — Pending |
| Research-first competitor teardown | Ground roadmap in Dec 2026 reality | — Pending |
| Phases continue from ≥678 | Highest roadmap phase seen 677 | — Pending |

## Evolution

This document evolves at phase transitions and milestone boundaries.

**After each phase transition:**
1. Requirements invalidated? → Out of Scope with reason
2. Requirements validated? → Validated with phase reference
3. New requirements emerged? → Active
4. Decisions → Key Decisions
5. What This Is still accurate?

**After each milestone:**
1. Full review
2. Core Value check
3. Audit Out of Scope
4. Update Context

---
*Last updated: 2026-12-21 after milestone v12.0 start*
