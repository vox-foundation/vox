# Phase 750: Live Orchestrator Observability (Local + Remote Axis) & Chaos E2E Gate - Context

**Gathered:** 2026-12-29
**Status:** Ready for planning
**Mode:** Smart Discuss recommended defaults (autonomous mode)

<domain>
## Phase Boundary

Stream live intra-turn tool-call start/end and sub-agent events into Chat; attribute `GuiAgentSummary`, real `PityDispatcher` queue metrics, and both `FileLockManager` file locks and resource lock holders; surface inline operator controls (pause/resume/cancel/priority/doubt/verify/approve); normalize daemon reconnect `replay_frame_value` frames; enable Remote Axis `chat` with live `/v1/ws` streams and authenticated human approval resolution; and verify via stateful Playwright E2E + CV Flywheel (`VOX_E2E_PORT`, `CDX-05`) and real 2-repo daemon chaos tests.
</domain>

<decisions>
## Implementation Decisions

### Observability Placement (Grey Area 3 Q1)
- Add a collapsible `Live Activity & Locks` deck inside `ChatExecutionRail` plus expandable tool-call trace rows on the active turn.

### Operator Controls (Grey Area 3 Q2)
- Provide direct inline controls (Pause/Resume scoped to matching session/agent, Cancel, Priority `<VoxSelect>`, Doubt/Verify, Approve/Reject HITL) on each live item; intentionally migrate legacy negative assertions in `ChatExecutionRail.test.tsx`, `ChatSurface.test.tsx`, and `Loquela.test.tsx`.

### Transport & Replay Status (Grey Area 3 Q3)
- Display an explicit live transport pill (`Local Daemon` / `Remote Gateway` / `Replaying...`) in `ChatExecutionRail` with automatic offset replay and zero `"UNKNOWN"` / duplicate-key rows or 90s stranded bubbles.

### Remote Axis & E2E Isolation
- Decouple optional host-only peripherals (`mic`, `oratio`, `models_host`, local-git fallback in `harness`) from blocking Remote `chat` while keeping `remote-gate-mesh-console.json` intact.
- Add Axis Chat/Hopper/Project/Plan/Approval tools to `http_gateway` `DEFAULT_ALLOWED_TOOLS` and scope authenticated remote human `vox_resolve_approval` calls with `CallerOrigin::HumanRemoteOperator`.
- Isolate E2E with `VOX_E2E_PORT` and ephemeral loopback daemon socket + tempdir `VOX_HOME` (`CDX-05`).
</decisions>

<code_context>
## Existing Code Insights

- `crates/vox-gui/src/commands/orchestrator.rs:64-66, 148-150` drops streams when `backend.is_remote()`.
- `crates/vox-gui/ui/vite.config.ts:4, 34-35` pins port `1420` (`strictPort: true`).
</code_context>

<specifics>
## Specific Ideas

Run `vox ci gui-tour-parity --write-fingerprint` once post-merge, never in parallel slices. Record `BLOCKED_EXTERNAL` honestly if external providers are unreachable.
</specifics>

<deferred>
## Deferred Ideas

None — scoped strictly to `OBS-01..05`.
</deferred>
