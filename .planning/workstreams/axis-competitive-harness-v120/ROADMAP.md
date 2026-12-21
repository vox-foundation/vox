# Roadmap: Competitive Axis Harness (v12.0)

## Overview

Ship Vox Axis as a competitive agent harness next to Warp, Cursor, Claude Code, Codex, and Antigravity by productizing existing backend power: editable task cockpit, parallel-by-default agents, free multi-API surface, risk dial beyond peers, unified observability river—with CV before/after proof mandatory.

## Milestones

- 🚧 **v12.0 Competitive Axis Harness** — Phases 678–683

## Phases

- [ ] **Phase 678: CV Baseline Freeze (Wave −1)** — Freeze harness-critical before metrics
- [ ] **Phase 679: Editable Task Cockpit** — Always-on human-steerable task list/DAG
- [ ] **Phase 680: Free-Pool Product Surface + Risk Dial** — Free-only orchestration UX + risk beyond peers
- [ ] **Phase 681: Parallel Agents by Default** — Fan-out, isolation, lifecycle, honest Sub-Agents
- [ ] **Phase 682: Unified Observability River** — Live Harness surface
- [ ] **Phase 683: Harness-Critical Polish + After CV** — Polish allowlist + ship-gate REPORT

## Phase Details

### Phase 678: CV Baseline Freeze (Wave −1)

**Goal:** Capture honest before state so later claims are measurable.  
**Depends on:** Nothing  
**Requirements:** CV-01  
**Success criteria:**
1. Baseline report JSON exists for harness-critical surfaces under `artifacts/axis-overhaul/before-<date>/`.
2. PNGs are not force-committed outside allowlist.
3. After-mode tooling refuses without this baseline.

### Phase 679: Editable Task Cockpit

**Goal:** Task list becomes the primary control plane.  
**Depends on:** None (CV-01 should exist first by process)  
**Requirements:** TASK-01..05  
**Success criteria:**
1. Chat always shows editable cockpit.
2. Rename/reorder/pin/split/cancel/doubt/verify work via hopper.
3. Human edits survive agent replan (Playwright).

### Phase 680: Free-Pool Product Surface + Risk Dial

**Goal:** Feel free multi-API orchestration; dial risk past peers safely.  
**Depends on:** 679 helpful but not hard-blocked  
**Requirements:** FREE-01..05, RISK-01..05  
**Success criteria:**
1. Free-only fail-closes paid routes; HUD shows budgets + last route.
2. Risk dial independent of cost; receipts on change.
3. Mutation + Playwright proofs green.

### Phase 681: Parallel Agents by Default

**Goal:** Parallel children are habitual, isolated, and visible.  
**Depends on:** 679 (cockpit), 680 (risk budget)  
**Requirements:** PAR-01..06  
**Success criteria:**
1. Batch confirm launches ≥2 isolated children.
2. Lifecycle visible; Sub-Agents honest.
3. Same-checkout multi-write refused.

### Phase 682: Unified Observability River

**Goal:** One live river for tools, tokens, free-pool, risk, children, receipts.  
**Depends on:** 679–681 event producers  
**Requirements:** RIV-01..05  
**Success criteria:**
1. HarnessRedirect gone; live river with filters + raw receipts.
2. Real empty/loading/error states.
3. Playwright sees tool + child events.

### Phase 683: Harness-Critical Polish + After CV

**Goal:** Ship bar: polish + after proof.  
**Depends on:** 678 baseline + 679–682 features  
**Requirements:** CV-02, CV-03, POL-01..03  
**Success criteria:**
1. Allowlisted surfaces pass 4-state + plain labels.
2. After REPORT.md shows improvement (or signed waivers).
3. Related tests green; milestone completable only with CV-03.

## Progress

| Phase | Requirements | Success criteria | Status |
|-------|--------------|------------------|--------|
| 678 | CV-01 | 3 | Not started |
| 679 | TASK-01..05 | 3 | Not started |
| 680 | FREE-01..05, RISK-01..05 | 3 | Not started |
| 681 | PAR-01..06 | 3 | Not started |
| 682 | RIV-01..05 | 3 | Not started |
| 683 | CV-02..03, POL-01..03 | 3 | Not started |

**Totals:** 6 phases · 31 requirements · 100% mapped

---
*Roadmap created: 2026-12-21*
