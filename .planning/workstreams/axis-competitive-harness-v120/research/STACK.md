# Project Research — Stack (v12.0 Competitive Axis Harness)

**Researched:** 2026-12-21  
**Confidence:** HIGH (repo-grounded)

## Question

What stack additions/changes are needed for editable task cockpit, parallel agents, free multi-API product surface, risk dial UX, and observability river?

## Existing (do not re-add)

| Layer | Already present | Location |
|-------|-----------------|----------|
| GUI shell | Tauri 2 + React + Tailwind v4 + Roman primitives | `crates/vox-gui/ui` |
| Task backend | Hopper RPCs, queue priority, task ledger sync | `vox-orchestrator`, `transport.ts`, `taskLedgerSync.ts` |
| Free routing | Economy default, Free/Fast tiers, usage budgets, `:free` OpenRouter bucket | `vox-orchestrator-models/usage.rs`, `vox-research-shim/selection/free_tier.rs`, `decide()` funnel |
| Risk | 4-D risk matrix, posture on tasks, HITL | `vox-orchestrator` runtime/types |
| Agent loop | Ranked tools, repair cascade, cache breakpoints, sub-agent types | `agent_loop`, MCP |
| Observability design | Harness River SSOT, Concilium stamps, turn receipts | architecture docs + Chat rail |
| CV proof | UI overhaul flywheel plan, Playwright e2e | `docs/plans/vox-axis-ui-overhaul/`, `ui/e2e` |

## Recommended additions (minimal)

1. **No new crates** — implement in `vox-gui` UI + thin orchestrator/MCP exposure; avoid `layers.toml` exceptions.
2. **Harness surface folder** — realize `crates/vox-gui/ui/src/components/surfaces/Harness/` per river design (replace `HarnessRedirect`).
3. **Task cockpit components** — promote Chat rail + Tasks into shared `TaskCockpit` (list + DAG) mounted in Chat and Tasks; reuse hopper RPCs.
4. **Parallel spawn API surface** — if missing: MCP/Tauri `spawn_child_agents` batch with worktree paths + lifecycle events (mirror Warp `run_agents` semantics on Vox stack). Prefer extending hopper batch (`hopper/batch.rs`) over new service.
5. **Free-pool HUD** — bind `UsageTracker` remaining budgets to BottomStatusBar + river strip; explain path from `decide()`/`routing_explain`.
6. **Risk dial control** — single plain-English control wired to existing posture RPC; receipt emission already partially present (`posture_audit`).
7. **CV baseline tooling** — implement Wave −1 from overhaul plan (`artifacts/axis-overhaul/before-*`, report JSON only in git).

## What NOT to add

- Separate “cloud agent host” product
- New LLM provider SDKs (must stay behind `vox_actor_runtime::llm`)
- Mermaid-only DAG libs if VoxDiagram/`vox-diagram` fences are preferred for docs; GUI may use existing canvas/Flow
- Full design-system rewrite — reuse Roman primitives

## Integration notes

- Secrets: any new provider keys via Clavis only.
- Tests: Playwright steppers for cockpit/parallel/free HUD/risk dial; Vitest related only.
- Docs: research/SSOTs under `docs/src/` with frontmatter if authored as permanent SSOT; planning stays in `.planning/workstreams/`.
