# Requirements: Vox — v12.0 Competitive Axis Harness

**Defined:** 2026-12-21  
**Workstream:** `axis-competitive-harness-v120`  
**Core Value:** See, edit, and steer multi-agent work like top harnesses while defaulting to free multi-API tokens, dialing risk further than peers when chosen, and never losing the trail.  
**Sources:** User milestone briefing; research/SUMMARY.md; existing Axis hopper/free/risk/river foundations.

## v1 Requirements

### CV proof (ship gate)

- [x] **CV-01**: Wave −1 baseline capture runs for harness-critical surfaces (Chat, Tasks, Sub-Agents, Flow, Runs, Needs You, Harness/redirect, status chrome) writing canonical `contracts/reports/axis-overhaul/before-<date>/report.json` (work copy under ui/artifacts) without committing PNGs.
- [x] **CV-02**: After mode refuses to run without a frozen baseline and produces per-surface after rows + `artifacts/axis-overhaul/REPORT.md` summarizing before→after.
- [x] **CV-03**: Milestone cannot be marked complete without CV-02 REPORT showing harness-critical surfaces improved or explicitly waived with user sign-off.

### Editable task cockpit

- [x] **TASK-01**: User always sees the active session task list/DAG from Chat without opening a separate dead-end panel.
- [x] **TASK-02**: User can rename, reorder, check off, cancel, pin, split, and add tasks mid-run via UI wired to hopper RPCs.
- [x] **TASK-03**: Human edits are sticky: agent replans merge and do not silently clobber pinned or human-edited nodes.
- [x] **TASK-04**: User can doubt and verify tasks from the cockpit with visible state transitions.
- [x] **TASK-05**: Playwright stepper covers edit/reorder/pin sticky against a simulated agent replan.

### Parallel agents by default

- [x] **PAR-01**: User can launch a batch of parallel child agents from a plan/cockpit selection with a confirmation card (editable prompts) before start.
- [x] **PAR-02**: Each child gets isolated workspace (worktree/branch policy); same-checkout multi-writers are refused.
- [x] **PAR-03**: Parallelizable plan nodes fan out by default under risk budget; user can force serial.
- [x] **PAR-04**: Lifecycle states (running, blocked, succeeded, failed) are visible per child with jump-to-river/Needs You.
- [x] **PAR-05**: Sub-Agents nav presents real child management (not a silent Concilium-only alias lie).
- [x] **PAR-06**: Playwright covers batch confirm → two isolated children → lifecycle terminal states.

### Free-tier multi-API product surface

- [x] **FREE-01**: User can enable Free-only mode that fail-closes paid routes (exhaust → local/MENS → explicit break-glass).
- [x] **FREE-02**: HUD shows remaining free budgets across configured free providers/pools and which pool served the last turn.
- [x] **FREE-03**: Turn receipt/explain shows provider, tier, and why chosen (`routing_explain` / decide path).
- [x] **FREE-04**: Mutation test: forcing a paid route under Free-only fails closed and is visible in UI.
- [x] **FREE-05**: Offline/local path remains usable when cloud free pools are empty (no hard dependency on paid cloud).

### Risk dial beyond peers

- [x] **RISK-01**: User has one plain-English risk dial (progressive levels) independent of cost/free pool.
- [x] **RISK-02**: Raising risk expands allowed tool/autonomy classes per existing matrix while keeping audit/receipts mandatory.
- [x] **RISK-03**: Lowering cost preference never weakens risk gates; raising risk never forces paid models.
- [x] **RISK-04**: Every dial change emits a sealed posture receipt visible in river/rail.
- [x] **RISK-05**: Playwright covers dial up/down + receipt + gate behavior smoke.

### Unified observability river

- [x] **RIV-01**: Harness surface replaces static redirect with live river of tools, tokens, free-pool events, risk, children, receipts.
- [x] **RIV-02**: User can filter river by child/session and open raw receipt payloads.
- [x] **RIV-03**: Empty, loading, and error river states are real (no mock happy-path-only).
- [x] **RIV-04**: Needs You / blocked child events deep-link into river context.
- [x] **RIV-05**: Playwright stepper covers live event appearance for tool + child lifecycle.

### Harness-critical polish

- [x] **POL-01**: Harness-critical surfaces meet 4-state checklist (empty/active/loading/error) with one primary CTA per region and no dead `() => {}` handlers in those paths.
- [x] **POL-02**: Primary labels use plain English (jargon crest-only) on cockpit, free HUD, risk dial, river.
- [x] **POL-03**: Related Vitest + Playwright for touched UI pass; no full-suite local runs required.

## Future Requirements

- Full 38-surface Roman UI overhaul waves 0–Final
- Competitive named-vendor scorecard JSON
- Cloud-hosted agents product
- Finish v11.7 Predict/Shell/Polyglot/Router spoke training
- Editor FIM autocomplete spoke

## Out of Scope

| Item | Reason |
|------|--------|
| Full 38-surface overhaul | Scope bleed; user deferred |
| Silent paid fallback in free-only | Trust breaker |
| Risk dial disabling receipts | Trust breaker |
| Second agent runtime in GUI | Split-brain |
| Committing CV PNGs outside allowlist | AGENTS.md / evidence policy |
| Monetized multi-tenant cloud harness | FOSS local-first core |

## Traceability

| Requirement | Phase | Status |
|-------------|-------|--------|
| CV-01 | 678 | Complete |
| CV-02 | 683 | Complete |
| CV-03 | 683 | Complete |
| TASK-01 | 679 | Complete |
| TASK-02 | 679 | Complete |
| TASK-03 | 679 | Complete |
| TASK-04 | 679 | Complete |
| TASK-05 | 679 | Complete |
| FREE-01 | 680 | Complete |
| FREE-02 | 680 | Complete |
| FREE-03 | 680 | Complete |
| FREE-04 | 680 | Complete |
| FREE-05 | 680 | Complete |
| RISK-01 | 680 | Complete |
| RISK-02 | 680 | Complete |
| RISK-03 | 680 | Complete |
| RISK-04 | 680 | Complete |
| RISK-05 | 680 | Complete |
| PAR-01 | 681 | Complete |
| PAR-02 | 681 | Complete |
| PAR-03 | 681 | Complete |
| PAR-04 | 681 | Complete |
| PAR-05 | 681 | Complete |
| PAR-06 | 681 | Complete |
| RIV-01 | 682 | Complete |
| RIV-02 | 682 | Complete |
| RIV-03 | 682 | Complete |
| RIV-04 | 682 | Complete |
| RIV-05 | 682 | Complete |
| POL-01 | 683 | Complete |
| POL-02 | 683 | Complete |
| POL-03 | 683 | Complete |

**Coverage:** 31/31 v1 requirements mapped to exactly one phase (678–683).

---
*Requirements defined: 2026-12-21*  
*Traceability filled by roadmap: 2026-12-21*
