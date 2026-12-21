# Project Research — Features (v12.0 Competitive Axis Harness)

**Researched:** 2026-12-21  
**Confidence:** HIGH

## Competitor table stakes (users expect)

| Feature | Warp/Oz | Cursor | Claude Code | Codex | Antigravity | Axis today |
|---------|---------|--------|-------------|-------|-------------|------------|
| Agent loop with tools | ✓ | ✓ | ✓ | ✓ | ✓ | ✓ strong |
| Plan / task list visible | partial | plan mode | plan mode | partial | DAG | rail exists, not cockpit |
| Manual edit tasks mid-run | weak | weak | weak | weak | worker packets | RPCs exist, UX thin |
| Parallel child agents | ✓ strong | secondary | subagents | skills | ✓ strong | possible, not default |
| Diff/review polish | good | **best** | CLI | CLI | critic | medium |
| Terminal agent | **best** | weak | strong | strong | IDE | Scriptorium strong |
| Free multi-API stitch | weak | weak | weak | weak | weak | **backend strong, UX weak** |
| Risk / autonomy dial | conservative | conservative | permissions | sandbox | worker rules | matrix exists, dial weak |
| Live observability | lifecycle inbox | shallow | transcript | transcript | DAG+critics | fragments + design |

## Table stakes for v12.0

1. **Always-on task list** editable during runs (rename, reorder, check off, split, cancel).
2. **Spawn N parallel agents** from one prompt/plan with isolation + status cards.
3. **See which free provider/model** served the turn and remaining free budget.
4. **Change risk posture** mid-session with immediate gate behavior change + receipt.
5. **One place** to watch tool calls, children, tokens, free-pool, risk (river).
6. **Before/after proof** that harness-critical surfaces improved (CV freeze).

## Differentiators (beat peers)

1. **Best free-tier-only orchestrator** — combine free quotas across OpenRouter `:free`, HF router, Google free, local/MENS without user juggling keys mid-flow.
2. **Risk beyond peers** — dial past competitor defaults while keeping sealed receipts and HITL on dangerous classes.
3. **Editable CAS task ledger** — not just a plan markdown; durable, syncable, doubt/verify.
4. **FOSS local-first** — full power offline with local models; free cloud is additive.
5. **Harness river + Concilium** — causal multi-agent observability peers lack.

## Anti-features

- Auto-send ghost/predict text
- Silent paid fallback when free-only mode on
- Risk dial that disables audit
- Parallel agents writing same worktree without isolation
- Shipping without CV baseline comparison

## Complexity notes

| Feature | Complexity | Depends on |
|---------|------------|------------|
| Task cockpit | M | hopper RPCs, Chat rail, TasksView |
| Parallel default | H | hopper batch, worktrees, lifecycle UI |
| Free-pool HUD | M | UsageTracker, decide explain |
| Risk dial | M | posture RPCs, gate wiring |
| Observability river | H | river design, event streams |
| CV proof | M | overhaul flywheel scripts |
