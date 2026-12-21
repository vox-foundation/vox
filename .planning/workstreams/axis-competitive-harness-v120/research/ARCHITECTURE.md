# Project Research — Architecture (v12.0 Competitive Axis Harness)

**Researched:** 2026-12-21  
**Confidence:** HIGH

## Target integration shape

```
User (Axis GUI)
  ├─ TaskCockpit (Chat rail + Tasks + DAG) ── hopper RPCs ──► vox-orchestrator queue
  ├─ Parallel spawn card ── batch/worktree policy ──► child agent sessions
  ├─ FreePoolHUD ── UsageTracker + decide()/routing_explain ──► providers
  ├─ RiskDial ── session posture RPCs ──► safety gates (independent of pool)
  └─ HarnessRiver surface ── event bus (tools, tokens, children, receipts)
        └─ replaces HarnessRedirect empty state
```

## New vs modified

| Component | Action | Notes |
|-----------|--------|-------|
| `TaskCockpit` shared UI | **New** (compose existing) | From PlanPanel, ChatExecutionRail, TasksView |
| Hopper / queue | **Extend** | Batch spawn, stickiness of human edits, parallel DAG edges |
| Worktree isolation policy | **New policy + docs** | One child ↔ one worktree/branch; no secondary worktree userdata writes |
| Free pool product API | **Expose** | Existing tracker + free_tier selection → Tauri DTOs + HUD |
| Risk dial | **Wire** | Existing matrix → single control + receipt |
| `surfaces/Harness/*` | **Implement** | Per axis-harness-river-design-2026.md |
| SubAgents surface | **Reconnect** | Today compatibility → ConciliumView; restore tree + lifecycle |
| CV Wave −1/after | **Add** | e2e + artifacts JSON |

## Data flow changes

1. **Human edit wins:** cockpit mutations write hopper immediately; agent plan proposals merge, never clobber pinned/human-edited nodes without prompt.
2. **Parallel default:** plan nodes marked `parallelizable` auto-fan-out under risk budget; user can force serial.
3. **Free-only mode:** `CostPreference::Economy` + free-only flag refuses paid routes; exhaust → local/MENS → explicit user break-glass.
4. **Risk independent of pool:** raising risk does not force paid models; lowering cost does not weaken gates.
5. **River subscription:** single multiplexed event stream (existing IPC/SSE patterns) tagged by session/child/tool.

## Build order (deps)

1. CV baseline freeze (no product deps)
2. Task cockpit (unlocks parallel UX)
3. Free-pool HUD + risk dial (status chrome; parallel to cockpit polish)
4. Parallel spawn + lifecycle cards (needs cockpit)
5. Harness river (consumes events from 2–4)
6. Harness-critical polish pass + after CV

## Competitor architecture patterns to borrow (not copy)

| Pattern | Source | Vox mapping |
|---------|--------|-------------|
| Batch confirm card before launch | Warp `run_agents` | Parallel spawn confirmation + edit prompts |
| Lifecycle inbox | Warp | River + Needs You |
| Worker owned_files partitions | Antigravity neon DAG | worktree + path ownership in child prompts |
| Permission modes | Claude Code | Risk dial + Approvals/Policies |
| Diff-first review | Cursor | Needs You + task verify + existing review surfaces |

## Boundaries

- LLM only via `vox_actor_runtime::llm`
- No new secrets env reads
- No `layers.toml` exceptions without user authorization
- GUI must not bake localhost origins into bundles
