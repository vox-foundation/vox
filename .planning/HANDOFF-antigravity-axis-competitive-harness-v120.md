# HANDOFF — Antigravity: Vox Axis Competitive Harness v12.0

| | |
|--|--|
| **Version** | 2.0 (critiqued rewrite) |
| **Date** | 2026-12-22 |
| **From** | Warp/Oz session (milestone + gap-closure) |
| **To** | Antigravity |
| **Branch tip** | `wip/v104-aurora-and-mens-v103` @ `3902de0e6` |
| **Do not restart** | Milestone is implemented; close residuals and land PR |

Also mirrored at repo root planning path if present:  
`.planning/HANDOFF-antigravity-axis-competitive-harness-v120.md` (prefer **this** workstream copy).

---

## TL;DR (60 seconds)

1. **Code is not on `main`.** Tip is local `3902de0e6` on `wip/v104-aurora-and-mens-v103`.
2. **Branch is ahead 9 / behind ~47** vs `origin/wip/v104-aurora-and-mens-v103` — treat rebase as the first engineering task, not a footnote.
3. **v12.0 control-plane shipped** (cockpit, free-only policy+strip, parallel batch, river feed, CV freeze). Audit: **passed with residuals**.
4. **Your job:** (A) rebase + green tests + real Playwright + PR; (B) UsageTracker budgets; (C) worktree provisioner + cockpit fan-out; (D) Chat/Needs You polish + after-CV refresh; (E) archive milestone.
5. **Forbidden:** mix PR #848 release work; Mens spoke training; paid fallback under free-only; second agent runtime; `git restore`/`reset --hard` of user files.

```bash
cd /Users/brbrainerd/dev/vox   # already on wip tip when this was committed
# If dirty with unrelated mods, use a clean worktree:
git fetch origin
git worktree add ../vox-wt-axis-v120 3902de0e6
cd ../vox-wt-axis-v120
git switch -c feat/axis-competitive-harness-v120   # PR branch name of your choosing
```

---

## 1. Critique of handoff v1 (why v2 exists)

| v1 weakness | Fix in v2 |
|-------------|-----------|
| Under-specified **ahead 9 / behind 47** | §3 rebase playbook with decision tree |
| Soft Playwright “may skip” left as OK | §7 hard DoD: specs must assert, not annotate-and-return |
| No **definition of done** for Wave A | §8 merge gates checklist |
| Stale “you’re on release-pipeline” orientation | Updated: tip is wip; release PR is contamination risk only |
| Residuals mixed with goals | Split: **Shipped** / **Partial** / **Deferred forever** / **Next work** |
| No testids / nav keys | §6 concrete selectors |
| No known bugs | §5 known bugs (render loop fixed; still document) |
| Handoff only at `.planning/` root | Canonical under **workstream** so it travels with milestone |
| Overlapping §9 and §12 | Single execution plan §8 |

---

## 2. Goals (user-locked — do not renegotiate)

### North star
Axis matches Warp/Cursor/Claude Code/Codex/Antigravity on **control + feel**, then beats them on:

1. Editable task cockpit (sticky human edits)
2. Parallel agents by default (isolated worktrees)
3. Best **free-tier multi-API** orchestrator (fail-closed free-only)
4. Risk dial **beyond** peers with sealed receipts (risk ⟂ cost)
5. Unified observability river
6. **Before/after CV proof** required to ship

**Done bar:** capability + harness-critical polish + CV proof.

### Core value
See, edit, and steer multi-agent work like top harnesses while defaulting to free multi-API tokens, dialing risk further than peers when chosen, and never losing the trail.

---

## 3. Branch / git reality (P0)

| Fact | Value |
|------|--------|
| Local tip | `3902de0e6` `fix(axis): close v12.0 harness limitations with live wiring` |
| On `origin/main`? | **No** |
| Tracking | `origin/wip/v104-aurora-and-mens-v103` — historically **ahead 9, behind ~47** |
| Workstream on tip? | Yes: `.planning/workstreams/axis-competitive-harness-v120/` |
| CV reports on tip? | Yes: `contracts/reports/axis-overhaul/` |

### Commit chain (must remain in PR)

```
f3c44bca9 docs: start milestone v12.0 Competitive Axis Harness
df4828c60 docs: complete v12.0 competitive harness research
3ea42aa74 docs: define milestone v12.0 requirements
53cf221a2 docs: create milestone v12.0 roadmap (6 phases)
1559feab5 feat(axis): freeze v12.0 Wave -1 CV baseline (678)
776908c96 feat(axis): TaskCockpit sticky edits (679)
e19293a3d feat(axis): free-only strip + risk dial (680)
88bb2e913 feat(axis): parallel + river + after REPORT (681-683)
3902de0e6 fix(axis): gap-closure live wiring
```

### Rebase decision tree

```
Is origin/wip tip mostly unrelated Mens/docs noise?
  YES → create feat/axis-competitive-harness-v120 from 3902de0e6
         rebase THAT onto origin/main (preferred for clean PR)
  NO  → rebase wip onto origin/main, resolve, push carefully
```

**Prefer:** new PR branch from `3902de0e6` → `git rebase origin/main` → force-with-lease only on the new branch.

**Avoid:** force-pushing `wip/v104-aurora-and-mens-v103` if others use it; avoid merging entire behind-47 soup into harness PR.

**Dirty tree rule:** commit/push **only** harness files. Unrelated modified ledgers/mcp/gemini/etc. on the working tree are **not** this milestone — leave them unstaged.

---

## 4. What is shipped (do not rebuild)

### Phases 678–683 + gap-closure

| Area | Key paths |
|------|-----------|
| CV tooling | `crates/vox-gui/ui/scripts/axis-overhaul-flywheel.mjs` (after without baseline → exit 2) |
| Proof | `contracts/reports/axis-overhaul/{before,after}-2026-12-21/report.json`, `REPORT.md` |
| Sticky tasks | `src/lib/taskStickyMerge.ts`, `TaskCockpit.tsx`, ChatSurface merge on `listPlanNodes` |
| Free + risk | `src/lib/freePoolRisk.ts`, `FreePoolRiskStrip.tsx` (+ routing popover mount) |
| Parallel | `src/lib/parallelAgents.ts`, `ParallelBatchConfirm.tsx` → `hopperSubmit` + affinity tags |
| Sub-Agents | `SubAgentsView.tsx` = batch UI + Concilium (not Concilium-only) |
| River | `HarnessRiver.tsx` event feed under `HarnessRedirect` + existing `HarnessRiverPanel` |
| Polish | Sidebar session section gated on real handlers; StaticBackendStatusProvider refresh |
| E2E | `e2e/axis-competitive-harness.spec.ts` |
| Planning | workstream PROJECT/REQUIREMENTS/ROADMAP/STATE + `v12.0-MILESTONE-AUDIT.md` (**passed**) |

### Unit tests (must stay 23 green)

```bash
pnpm --dir crates/vox-gui/ui exec vitest run \
  src/lib/freePoolRisk.test.ts \
  src/lib/taskStickyMerge.test.ts \
  src/lib/parallelAgents.test.ts \
  src/components/layout/FreePoolRiskStrip.test.tsx \
  src/components/surfaces/Chat/TaskCockpit.test.tsx \
  src/components/surfaces/SubAgents/ParallelBatchConfirm.test.tsx \
  src/components/surfaces/Harness/HarnessRiver.test.tsx
```

### Known bug already fixed

`FreePoolRiskStrip` infinite re-render: default `freeBudgets`/`candidates` arrays were new every render. **Must** keep module-level `DEFAULT_FREE_BUDGETS` / `DEFAULT_CANDIDATES`. Unit tests must `vi.mock('../../transport')` and prefer `liveExplain={false}` unless testing live path.

---

## 5. Honest status (not the checkbox fiction)

### Met
- CV-01..03 tooling + REPORT (static metrics; pixel matrix optional)
- TASK-01 always-on cockpit chrome
- TASK-03 sticky merge on fetch + pure merge tests
- PAR-02 isolation refuse same worktree
- PAR-05 honest Sub-Agents surface
- FREE-01/04 policy fail-closed paid under free-only
- FREE-05 local fallback path in policy
- RISK dial UI independent of cost + receipt events
- RIV event feed empty/list/payload + Needs You → `vox:harness-river-focus`

### Partial (Antigravity closes these)
| ID | Gap |
|----|-----|
| TASK-02/04 | Reorder/doubt/verify still rail-centric |
| TASK-05, PAR-06, RISK-05, RIV-05 | Playwright often soft-skips if nav misses surface |
| PAR-01 | `hopperSubmit` + tags ≠ full multi-agent runtime / worktree create |
| PAR-03 | Fan-out helper exists; not default cockpit UX |
| PAR-04 | Lifecycle local after launch; weak jump-to-river |
| FREE-02 | Budgets coarse (explain candidate proxy), not UsageTracker ledger |
| FREE-03 | explainRouting polled; last-turn receipt not first-class |
| RISK-02 | Posture RPC set; matrix expansion not mutation-proven |
| RIV-01 full bus | Tool/token SSE multiplex still partial |
| POL-01 Chat/Needs You | Button clouds still large; status-chrome improved 56.4→81.4 |

### Deferred forever (unless user re-opens)
1. Full 38-surface Roman overhaul  
2. Named vendor scorecard JSON  
3. Cloud multi-tenant agents product  
4. v11.7 Mens spoke training remainder  
5. Editor FIM  
6. Silent paid fallback under free-only  
7. Risk dial disabling audit  
8. Second GUI agent runtime  
9. Committing CV PNGs outside allowlist  
10. Separate local↔cloud marketing pillar  

---

## 6. Concrete UI contracts (for Playwright / wiring)

| Surface | testid / hook |
|---------|----------------|
| Task cockpit | `task-cockpit`, `task-cockpit-count`, `task-cockpit-empty-hint`, `task-cockpit-pin-*`, `task-cockpit-split-*` |
| Free/risk strip | `free-pool-risk-strip`, `free-pool-cost-*`, `risk-dial-*`, `free-pool-budgets`, `free-pool-route-explain` |
| Parallel batch | `parallel-batch-confirm`, `parallel-batch-launch`, `parallel-batch-lifecycle`, `parallel-batch-isolation-warn` |
| Sub-Agents root | `sub-agents-surface` |
| River | `harness-river`, `harness-river-empty`, `harness-river-list`, `harness-river-filter`, `harness-river-payload` |
| Redirect shell | `harness-redirect-with-river` |
| Needs You → river | `window` event `vox:harness-river-focus` detail `{ kind, feedbackId }` |
| Posture receipts | `vox:free-pool-posture-receipt` |
| Task ledger | `vox:task-ledger-delta` (pre-existing) |

**Transport already used:** `hopperSubmit`, `explainRouting`, `setSessionChatPosture`, `listPlanNodes`.

---

## 7. Residual backlog (priority = user “goals met”)

### P0 — Land
1. Clean PR branch from `3902de0e6` rebased onto `origin/main`
2. 23 unit tests + `pnpm --dir crates/vox-gui/ui typecheck`
3. Playwright: **fail if surface missing** (remove soft return); navigate via real nav keys
4. PR body includes REPORT table + handoff link + test paste

### P1 — Free multi-API real (FREE-02)
5. Tauri DTO from UsageTracker / credit health: remaining free per pool + last route provider/tier  
6. Bind into `FreePoolRiskStrip` (no invented numbers)  
7. Boundary test: free empty → local; paid refused under free-only at RPC if missing

### P2 — Parallel density (PAR)
8. Worktree provisioner on Launch (`git worktree add` or daemon SSOT)  
9. Cockpit “Run parallel” from plan nodes + force-serial toggle  
10. Blocked child → river event + optional navigate harness  

### P3 — Risk proof (RISK-02)
11. Mutation/integration: raise risk expands tool/autonomy classes  
12. Receipt visible in river + optional rail badge  

### P4 — Polish + proof
13. Chat + Needs You cluster collapse (one primary CTA / region)  
14. `axis-overhaul-flywheel --mode after --baseline before-2026-12-21` + REPORT refresh  
15. Optional pixel CV — not blocking if static REPORT honest  

### P5 — GSD
16. Archive v12.0 (`complete-milestone` or manual)  
17. Track P1–P4 as **v12.1** workstream if PR must ship thin  

---

## 8. Execution plan + definition of done

### Wave A — PR hygiene (DoD)

- [ ] Worktree/branch based on `3902de0e6`, rebased to current `main`
- [ ] Only harness-related paths in the PR diff
- [ ] 23/23 unit tests pass
- [ ] UI typecheck passes
- [ ] Playwright: all 3 tests **assert** primary testids (no early return success)
- [ ] PR open to `main` with REPORT + commands
- [ ] CI green or known unrelated flakes documented

### Wave B — Free budgets DoD
- [ ] Live remaining free quotas from backend
- [ ] HUD matches backend under free-only exhaust scenarios
- [ ] Tests for refuse-paid and local fallback

### Wave C — Parallel DoD
- [ ] Launch creates isolated workspaces (or documented daemon contract + test)
- [ ] Cockpit can start batch from plan
- [ ] Isolation still refuses same checkout

### Wave D — Polish DoD
- [ ] Chat and/or Needs You dead/button metrics improve in after REPORT **or** user-signed waiver in REPORT
- [ ] Milestone archived

### Stop conditions
- No release-pipeline commits  
- No Mens spoke training  
- No free-only → paid silent path  
- No new crates without user-authorized layer edges  
- No claiming composite wins without REPORT delta  

---

## 9. Verification commands

```bash
# Unit
pnpm --dir crates/vox-gui/ui exec vitest run \
  src/lib/freePoolRisk.test.ts \
  src/lib/taskStickyMerge.test.ts \
  src/lib/parallelAgents.test.ts \
  src/components/layout/FreePoolRiskStrip.test.tsx \
  src/components/surfaces/Chat/TaskCockpit.test.tsx \
  src/components/surfaces/SubAgents/ParallelBatchConfirm.test.tsx \
  src/components/surfaces/Harness/HarnessRiver.test.tsx

pnpm --dir crates/vox-gui/ui typecheck

pnpm --dir crates/vox-gui/ui exec playwright test e2e/axis-competitive-harness.spec.ts

node crates/vox-gui/ui/scripts/axis-overhaul-flywheel.mjs --mode after --baseline before-2026-12-21
node crates/vox-gui/ui/scripts/axis-overhaul-flywheel.mjs --mode after; echo exit=$?  # expect 2
```

---

## 10. AGENTS.md constraints (session-critical)

- Never `git checkout --`, `git restore`, `git reset --hard`, `git clean -fd` on user work  
- LLM only `vox_actor_runtime::llm`; secrets Clavis; crypto `vox-crypto`  
- Local: touched crates only; no `--workspace` / full Vitest / `act` without `FULL=1`  
- No `cargo fmt --all`; no concurrent cargo; no new layer exceptions without user OK  
- New permanent docs under `docs/src/` need frontmatter + kb:summary  
- Prefer `.vox` automation; no archive/ for feature design  

---

## 11. Pointers

```
.planning/workstreams/axis-competitive-harness-v120/
  PROJECT.md REQUIREMENTS.md ROADMAP.md STATE.md
  v12.0-MILESTONE-AUDIT.md
  HANDOFF-ANTIGRAVITY.md          ← this file
  research/ SUMMARY.md …
  phases/678-* … 683-*
contracts/reports/axis-overhaul/REPORT.md
docs/plans/vox-axis-ui-overhaul/01-*.md
docs/plans/vox-axis-ui-overhaul/03-antigravity-neon-parallel-dag.md
docs/src/architecture/axis-harness-river-design-2026.md
```

---

## 12. Message to Antigravity

You inherit a **control plane that is 80% productized**. Do not re-scaffold TaskCockpit / freePoolRisk / ParallelBatch / HarnessRiver.

**First commit after reading this:** rebase/PR hygiene only.  
**Second arc:** UsageTracker budgets + worktree provisioner — that is what makes “best free-tier multi-API” and “parallel like Warp” **true**.  
**Then** polish Chat/Needs You and refresh after-CV REPORT.  
**Finally** archive v12.0 / open v12.1 for leftovers.

If blocked on backend DTOs, ship the thinnest Tauri read model + UI bind + tests — no second orchestrator.

---

## 13. Intake checklist

- [ ] On code @ `3902de0e6` (or rebased successor) with workstream + axis-overhaul present  
- [ ] Read this HANDOFF end-to-end  
- [ ] 23 unit tests green  
- [ ] Playwright asserts (not soft-skip)  
- [ ] PR to main, harness-only  
- [ ] P1–P4 tracked  
- [ ] Deferrals §5 untouched without user OK  

---

*Handoff v2.0 — 2026-12-22*
