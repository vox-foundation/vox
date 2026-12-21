# Project Research — Pitfalls (v12.0 Competitive Axis Harness)

**Researched:** 2026-12-21  
**Confidence:** HIGH

## Pitfalls when adding competitive harness UX to Axis

### 1. Parallel agents without isolation
**Sign:** Same-branch file thrash, corrupted userdata from secondary worktrees.  
**Prevent:** Enforce worktree-per-child; block live home writes from secondary worktrees (`worktree-setup.vox` policy); path ownership in prompts.  
**Phase:** Parallel agents phase.

### 2. Free-only mode that silently bills
**Sign:** Paid OpenRouter model used when HUD said free.  
**Prevent:** Egress/route tests; free-only flag fail-closed; turn receipt shows provider+tier; mutation tests.  
**Phase:** Free-pool product surface.

### 3. Risk dial coupled to model pool
**Sign:** “Higher risk” forces expensive models or “Economy” weakens gates.  
**Prevent:** Keep runtime invariant: risk ⟂ cost preference (already documented); UI copy states independence; tests.  
**Phase:** Risk dial.

### 4. Task cockpit clobbered by agent replans
**Sign:** User renames task; next turn resets title.  
**Prevent:** Human-edit sticky bit / pin; merge policy; Playwright.  
**Phase:** Task cockpit.

### 5. Building a second agent runtime
**Sign:** New “Axis agent” loop bypassing orchestrator.  
**Prevent:** Reuse hopper + agent_loop + MCP; GUI is control plane only.  
**Phase:** All.

### 6. River as pretty static SVG
**Sign:** Harness surface ships mock data.  
**Prevent:** Live event subscription required for phase done; empty/error states real.  
**Phase:** Observability river.

### 7. CV proof without frozen baseline
**Sign:** After scores with no before.  
**Prevent:** Wave −1 first commit; after refuses without baseline (overhaul plan).  
**Phase:** First and last.

### 8. Scope explosion into 38-surface overhaul
**Sign:** Milestone stalls on Gamify/Ludus.  
**Prevent:** Harness-critical allowlist only (Chat, Tasks, Sub-Agents, Flow, Runs, Needs You, Harness, status chrome).  
**Phase:** Polish/CV.

### 9. New crate edges / banned imports
**Sign:** `vox ci crate-edges` fail; direct provider SDK.  
**Prevent:** No new workspace deps without proposal; LLM funnel only.  
**Phase:** All.

### 10. SubAgents still a Concilium alias
**Sign:** Users can’t manage children where nav says Sub-Agents.  
**Prevent:** Dedicated lifecycle tree or honest rename; don’t ship dual-lie.  
**Phase:** Parallel agents / river.
