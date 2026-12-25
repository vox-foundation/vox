# Project Research Summary

**Project:** Vox Axis — Competitive Harness  
**Domain:** Agent harness IDE / multi-agent orchestration GUI  
**Researched:** 2026-12-21  
**Confidence:** HIGH

## Executive Summary

Axis already has a **stronger backend** than most Dec 2026 harnesses (free-pool routing, risk matrix, hopper task ledger, SOTA agent loop, Concilium stamps). It loses on **product surface**: tasks aren’t the cockpit, parallel isn’t habitual, free multi-API isn’t felt, the harness river is still a design, and Sub-Agents is a Concilium compatibility shim.

The winning approach is **not a new runtime**—compose hopper + `decide()` + usage budgets + existing chat rail into a Warp/Antigravity-class control plane, with free-only orchestration and a risk dial that peers refuse, proved by frozen CV before/after on harness-critical surfaces.

Key risks: silent paid fallback, parallel without worktrees, agent clobbering human task edits, river shipping as mock UI, and scope bleed into full 38-surface overhaul.

## Key Findings

### Recommended Stack

Stay on Tauri/React/orchestrator. No new crates. Implement Harness surface, TaskCockpit composition, free-pool HUD bindings, risk dial wiring, parallel batch/worktree policy, CV Wave −1 tooling.

**Core technologies:**
- Existing hopper RPCs + queue — task source of truth
- `UsageTracker` + free_tier/`decide()` — free multi-API
- Risk posture RPCs + matrix — dial beyond peers
- Harness river design + event IPC — observability
- Playwright CV overhaul plan — proof

### Expected Features

**Must have (table stakes):**
- Editable always-on task cockpit
- Parallel spawn with lifecycle UI
- Free provider visibility + free-only mode
- Risk dial with receipts
- Live observability river
- CV before/after freeze

**Should have (competitive):**
- Best free-tier multi-API stitch
- Risk beyond peer defaults with audit intact
- Human-edit sticky ledger
- Worktree-isolated fan-out

**Defer (v2+):**
- Full 38-surface Roman overhaul
- Named vendor scorecard JSON
- Cloud-hosted agent product
- v11.7 remaining spoke training

### Architecture Approach

GUI control plane over existing orchestrator. TaskCockpit + Parallel spawn + FreePoolHUD + RiskDial feed HarnessRiver. Risk ⟂ cost. Free-only fail-closed.

**Major components:**
1. TaskCockpit — human-steerable ledger
2. Parallel agent batch + isolation
3. Free-pool product surface
4. Risk dial + receipts
5. Harness river surface
6. CV proof pipeline

### Critical Pitfalls

1. **Parallel without isolation** — worktree-per-child mandatory
2. **Silent paid fallback** — free-only fail-closed + receipt tests
3. **Risk coupled to pool** — preserve independence
4. **Agent clobbers human tasks** — sticky human edits
5. **Mock river / no CV baseline** — live events + Wave −1 first

## Implications for Roadmap

### Phase 678: CV Baseline Freeze (Wave −1)
**Rationale:** Proof cannot be retrofitted.  
**Delivers:** `artifacts/axis-overhaul/before-*/report.json` for harness-critical surfaces.  
**Avoids:** Pitfall 7.

### Phase 679: Editable Task Cockpit
**Rationale:** Foundation for parallel and observability.  
**Delivers:** Always-on editable list/DAG; human sticky edits.  
**Avoids:** Pitfall 4.

### Phase 680: Free-Pool Product Surface + Risk Dial
**Rationale:** Status chrome; parallel to cockpit polish; differentiators.  
**Delivers:** Free-only mode, meters, explain; risk dial + receipts.  
**Avoids:** Pitfalls 2–3.

### Phase 681: Parallel Agents by Default
**Rationale:** Needs cockpit + risk budget.  
**Delivers:** Fan-out, worktrees, confirm cards, lifecycle, Sub-Agents truth.  
**Avoids:** Pitfalls 1, 10.

### Phase 682: Unified Observability River
**Rationale:** Consumes events from prior phases.  
**Delivers:** Live Harness river replacing redirect.  
**Avoids:** Pitfall 6.

### Phase 683: Harness-Critical Polish + After CV
**Rationale:** Done bar requires polish + after proof.  
**Delivers:** Allowlisted surface polish, after reports, REPORT.md contact-sheet refs.  
**Avoids:** Pitfall 8.

### Phase Ordering Rationale

- Baseline first so every later phase can prove deltas
- Cockpit before parallel (UI + merge semantics)
- Free/risk chrome before/with parallel (budgets constrain fan-out)
- River after producers exist
- After-CV last as ship gate

### Research Flags

- **Phase 681:** Confirm exact hopper batch/spawn APIs vs new Tauri commands (spike)
- **Phase 682:** Confirm live event bus endpoints for tool/child/token streams
- **Phase 680:** Enumerate free provider budget keys actually populated in UsageTracker

Phases with standard patterns:
- **678, 679, 683:** UI composition + Playwright

## Confidence Assessment

| Area | Confidence | Notes |
|------|------------|-------|
| Stack | HIGH | In-repo |
| Features | HIGH | Competitor teardown + Axis gaps |
| Architecture | HIGH | River design + existing modules |
| Pitfalls | HIGH | AGENTS.md + prior milestones |

**Overall confidence:** HIGH

### Gaps to Address

- Exact parallel spawn API surface completeness — spike in 681 planning
- Whether Sub-Agents should remain label or rename to Agent council — decide in 681 discuss
- Free budget key coverage across providers — measure in 680

## Sources

### Primary (HIGH confidence)
- Repo: hopper RPCs, usage.rs, free_tier.rs, runtime risk, Tasks/SubAgents/Chat UI
- `docs/src/architecture/axis-harness-river-design-2026.md`
- `docs/src/architecture/claude-code-harness-mechanics-2026-07-30.md`
- `docs/src/architecture/free-by-default-audit-2026-05-24.md`
- `docs/src/architecture/local-mesh-cloud-lifecycle-and-routing-research-2026.md`
- `docs/plans/vox-axis-ui-overhaul/01-*.md`, `03-*.md`
- Warp agent runtime patterns (this session harness): run_agents, lifecycle, confirm cards

### Secondary (MEDIUM confidence)
- Dec 2026 peer feature matrix (product knowledge; not all APIs re-verified live today)

---
*Research completed: 2026-12-21*  
*Ready for roadmap: yes*
